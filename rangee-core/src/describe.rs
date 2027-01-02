//! Titles, captions and keywords proposed by a vision model, asked through Ollama
//! (<https://ollama.com>) at an address the user sets: the program that
//! runs the model, on this computer unless they say otherwise. A proposal
//! only fills what the user left empty, and rangée remembers what it
//! wrote, to tell it from what they typed and to write it again with
//! another model.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};

use crate::albums::Change;
use crate::commons::Told;
use crate::folder_db::{FileRecord, FolderDb};
use crate::keyword_list::listed;
use crate::keyword_tree::{Branch, KeywordTree};
use crate::quality::{Measures, alike_groups};
use crate::thumbs::{encoded_small, picture_within};
use crate::xmp::{Annotations, sidecar_name, write_sidecar};
use crate::{Error, Result};

/// Where Ollama answers on the computer it runs on.
pub const USUAL_ADDRESS: &str = "http://localhost:11434";
/// The longer side of the picture a model is shown, in pixels: vision
/// models reduce what they are given to less than this anyway.
const EDGE: u32 = 1024;
/// A model that is not loaded yet takes a while to answer its first
/// question.
const TIMEOUT: Duration = Duration::from_secs(600);
const LISTING_TIMEOUT: Duration = Duration::from_secs(10);
const MOST_KEYWORDS: usize = 12;
/// The longest caption and the longest keyword a model may write, in
/// characters: one that starts to repeat itself does not stop by itself.
const LONGEST_CAPTION: usize = 300;
const LONGEST_KEYWORD: usize = 30;
/// How long Ollama keeps the model ready after a photo: loading it again
/// takes longer than describing a photo, and photos are also asked about
/// one at a time, minutes apart.
const KEPT_READY: &str = "30m";
/// The room the model is given for the question and its answer, in
/// tokens: both are short, and a model with less room fits more of itself
/// on the graphics card, where it is several times faster.
const ROOM: u32 = 2048;
/// The most the model may answer, in tokens: a sentence and twelve
/// keywords take about half of it, and a model that rambles is cut short.
const LONGEST_ANSWER: u32 = 256;

/// The fields of the answer. Their names tell the language as well: told in
/// the question only, a model answers in English. The keywords come first
/// (fields are in the order of their names): after a sentence in another
/// language, a model goes on in it.
const KEYWORDS_FIELD: &str = "keywords_in_English";
const CAPTION_FIELD: &str = "sentence_in_";
const TITLE_FIELD: &str = "title_in_";

/// How many keywords the model is asked to sort at once, and the most it
/// may then answer, in tokens. Asked about more, it puts most of them in
/// the branch it began with.
const SORTED_AT_ONCE: usize = 10;
const LONGEST_SORTING: u32 = 600;

/// The field of a text the model writes or translates, with its language as
/// for a caption, and the most it may answer, in tokens: a text to translate
/// is in the question as well, and both are to fit in [`ROOM`].
const TEXT_FIELD: &str = "text_in_";
const LONGEST_TEXT: u32 = 900;
/// For the page of a photo on Commons: longer texts, in several languages.
const PAGE_ROOM: u32 = 4096;
const LONGEST_PAGE: u32 = 1800;
const LONGEST_TITLE: usize = 100;
const LONGEST_PAGE_CAPTION: usize = 200;
const LONGEST_DESCRIPTION: usize = 500;
const MOST_CATEGORIES: usize = 8;
const MOST_SUBJECTS: usize = 6;
/// How much of what is said of the photos of a post the model is told, in
/// characters: less than half of [`ROOM`].
const MOST_SAID: usize = 3000;
/// The longest question a script may ask about a photo, with the answers it
/// gives to choose from, in characters: the photo takes most of [`ROOM`].
pub const LONGEST_QUESTION: usize = 1000;
/// Posts as people write them: an album, what its photos show, and the post.
/// Told the tone without examples, small models write bad poetry or describe
/// the photos once more. No city: asked for Portuguese, the model gave the
/// post about Lisbon that was here as its own.
const POSTS: [(Option<&str>, &str, &str); 4] = [
    (
        Some("A week on the boat"),
        "A sailing boat is moored in a small harbour. A plate of grilled fish on a wooden table.",
        "Back from a week on the boat! Sun, fish, and very little sleep.",
    ),
    (
        Some("Village fair"),
        "Children wait in line in front of a carousel. An old man plays the accordion on a bench.",
        "Great afternoon at the village fair. See you next year!",
    ),
    (
        None,
        "Fog covers a field at dawn, with a single tree.",
        "Foggy morning. Glad I had the camera with me.",
    ),
    (
        None,
        "A baby laughs in a high chair, with food on her face. A baby holds a spoon.",
        "Lunch is going well, as you can see 😄",
    ),
];

/// The longest line of a memory, in characters. One that reaches it was cut.
const LONGEST_LINE: usize = 100;
/// Memories as they are told on a card, for the same reason as [`POSTS`].
const LINES: [(&str, &str, &str, &str); 3] = [
    (
        "Village fair",
        "2021-07",
        "Children wait in front of a carousel. An old man plays the accordion on a bench.",
        "Carousels, accordion and a long queue",
    ),
    (
        "Tom",
        "2018 – 2023",
        "A baby sleeps in a cot. A boy rides a small bicycle. A boy holds a school bag.",
        "From the cot to the first school bag",
    ),
    (
        "3 years ago",
        "2022-02-11",
        "Snow covers a street. Two people pull a sledge.",
        "A street under the snow, and a sledge",
    ),
];

/// What a model says of a photo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proposal {
    /// `None` when it was not asked for one.
    pub title: Option<String>,
    pub caption: String,
    pub keywords: Vec<String>,
}

/// A language, by its code and by its name in English.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

/// What is known of a photo that a picture does not show; empty where
/// nothing is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PhotoFacts {
    pub album: String,
    pub place: String,
    pub people: Vec<String>,
    pub caption: String,
}

/// What a model writes for the page of a photo on Commons. The categories
/// and subjects are names in English that may be of nothing there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageDraft {
    pub title: String,
    pub texts: Vec<Told>,
    pub categories: Vec<String>,
    pub subjects: Vec<String>,
}

/// What a model wrote in the title, the caption and the keywords of a photo;
/// empty where it wrote nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Described {
    pub model: String,
    /// `None` when no model was ever asked for one.
    pub title: Option<String>,
    pub caption: String,
    pub keywords: Vec<String>,
}

fn same_word(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// What a model may write of a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Open {
    pub title: bool,
    pub caption: bool,
    pub keywords: bool,
}

impl Described {
    /// Whether the title of a photo is still the one the model wrote.
    fn wrote_title_of(&self, said: &Annotations) -> bool {
        !said.title.is_empty() && self.title.as_ref() == Some(&said.title)
    }

    /// Whether the caption of a photo is still the one the model wrote.
    fn wrote_caption_of(&self, said: &Annotations) -> bool {
        !self.caption.is_empty() && self.caption == said.caption
    }

    /// Whether the keywords of a photo are all among those the model
    /// wrote.
    fn wrote_keywords_of(&self, said: &Annotations) -> bool {
        !said.keywords.is_empty()
            && said
                .keywords
                .iter()
                .all(|word| self.keywords.iter().any(|written| same_word(written, word)))
    }

    /// Whether what is said of a photo still holds text of the model.
    pub fn shows_in(&self, said: &Annotations) -> bool {
        self.wrote_title_of(said) || self.wrote_caption_of(said) || self.wrote_keywords_of(said)
    }
}

/// Which of the title, the caption and the keywords of a photo a model may
/// write: each when it is empty, or still as a model wrote it.
pub fn open_to_a_model(said: &Annotations, before: Option<&Described>) -> Open {
    Open {
        title: said.title.is_empty() || before.is_some_and(|before| before.wrote_title_of(said)),
        caption: said.caption.is_empty()
            || before.is_some_and(|before| before.wrote_caption_of(said)),
        keywords: said.keywords.is_empty()
            || before.is_some_and(|before| before.wrote_keywords_of(said)),
    }
}

/// What a proposal changes in what is said of a photo, and what the model
/// will then have written there. What the user typed is never replaced.
pub fn filling(
    said: &Annotations,
    before: Option<&Described>,
    model: &str,
    proposal: &Proposal,
) -> (Change, Described) {
    let open = open_to_a_model(said, before);
    let title = (proposal.title.clone()).filter(|title| open.title && !title.is_empty());
    let caption = open.caption && !proposal.caption.is_empty();
    let keywords = open.keywords && !proposal.keywords.is_empty();
    let change = Change {
        title: title.clone(),
        caption: caption.then(|| proposal.caption.clone()),
        remove_keywords: match keywords {
            true => said.keywords.clone(),
            false => Vec::new(),
        },
        add_keywords: match keywords {
            true => proposal.keywords.clone(),
            false => Vec::new(),
        },
        ..Change::default()
    };
    let wrote = Described {
        model: model.to_string(),
        title: match (title, before) {
            (Some(title), _) => Some(title),
            // As for the caption below.
            (None, Some(before)) if before.wrote_title_of(said) => before.title.clone(),
            // One was asked for, now or before, and none is there.
            (None, _) => (proposal.title.as_ref())
                .or(before.and_then(|before| before.title.as_ref()))
                .map(|_| String::new()),
        },
        caption: match (caption, before) {
            (true, _) => proposal.caption.clone(),
            // Not asked for one this time: the one there is still a model's.
            (false, Some(before)) if before.wrote_caption_of(said) => before.caption.clone(),
            (false, _) => String::new(),
        },
        keywords: change.add_keywords.clone(),
    };
    (change, wrote)
}

/// The proposal in the answer of Ollama: the text of the model, itself
/// JSON. Keywords are words of the list (see [`listed`]), each once: what
/// it does not have is left out.
pub fn proposal_in(answer: &Value) -> std::result::Result<Proposal, String> {
    let text = answer["response"]
        .as_str()
        .ok_or("the answer holds no text of the model")?;
    let said: Value = serde_json::from_str(text)
        .map_err(|error| format!("the model did not answer as asked: {error}"))?;
    let mut keywords: Vec<String> = Vec::new();
    for word in said[KEYWORDS_FIELD].as_array().into_iter().flatten() {
        if let Some(word) = word.as_str().and_then(listed)
            && !keywords.iter().any(|known| known == word)
        {
            keywords.push(word.to_string());
        }
    }
    let text = |start: &str| {
        let fields = said.as_object().into_iter().flatten();
        let mut named = fields.filter(|(field, _)| field.starts_with(start));
        let text = named.next()?.1.as_str().unwrap_or_default();
        Some(text.trim().to_string())
    };
    Ok(Proposal {
        // A title is no sentence, though a model may end it as one.
        title: text(TITLE_FIELD).map(|title| title.trim_end_matches('.').to_string()),
        caption: text(CAPTION_FIELD).unwrap_or_default(),
        keywords,
    })
}

fn failed(error: ureq::Error) -> Error {
    broken(error)
}

fn broken(error: impl std::fmt::Display) -> Error {
    Error::Describing(error.to_string())
}

/// The models Ollama holds that can be asked for a text, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Installed {
    pub writing: Vec<String>,
    /// Those that can also look at a picture.
    pub seeing: Vec<String>,
}

/// Asks Ollama, at this address, which models it holds.
pub fn installed(address: &str) -> Result<Installed> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(LISTING_TIMEOUT))
        .build()
        .into();
    let address = address.trim_end_matches('/');
    let held: Value = agent
        .get(format!("{address}/api/tags"))
        .call()
        .map_err(failed)?
        .body_mut()
        .read_json()
        .map_err(failed)?;
    let mut models = Installed::default();
    for model in held["models"].as_array().into_iter().flatten() {
        let Some(name) = model["name"].as_str() else {
            continue;
        };
        let about: Value = agent
            .post(format!("{address}/api/show"))
            .send_json(json!({ "model": name }))
            .map_err(failed)?
            .body_mut()
            .read_json()
            .map_err(failed)?;
        let can = |what: &str| {
            about["capabilities"]
                .as_array()
                .is_some_and(|able| able.iter().any(|able| able == what))
        };
        if can("completion") {
            models.writing.push(name.to_string());
            if can("vision") {
                models.seeing.push(name.to_string());
            }
        }
    }
    models.writing.sort();
    models.seeing.sort();
    Ok(models)
}

/// Asks one model of Ollama what photos show.
pub struct Describer {
    agent: ureq::Agent,
    address: String,
    model: String,
    language: String,
    alike_limit: Option<u32>,
    texts: bool,
}

impl Describer {
    /// `language` is the one the model is asked to write titles and captions
    /// in, by its English name.
    pub fn new(address: &str, model: &str, language: &str) -> Describer {
        Describer {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(TIMEOUT))
                .build()
                .into(),
            address: address.trim_end_matches('/').to_string(),
            model: model.to_string(),
            language: language.to_string(),
            alike_limit: None,
            texts: true,
        }
    }

    /// Has photos of an album that look alike share one description: the
    /// model is asked about one of them only. They look alike as in
    /// [`alike_groups`], their fingerprints differing by `limit` bits at
    /// most.
    pub fn sharing_between_alike(mut self, limit: u32) -> Describer {
        self.alike_limit = Some(limit);
        self
    }

    /// Has the model write keywords, and neither title nor caption.
    pub fn keywords_only(mut self) -> Describer {
        self.texts = false;
        self
    }

    /// Whether it writes titles and captions, and not only keywords.
    pub fn writes_texts(&self) -> bool {
        self.texts
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// What the model says of a picture, sent as a JPEG.
    fn describe(&self, jpeg: &[u8]) -> Result<std::result::Result<Proposal, String>> {
        let mut prompt =
            "Describe this photograph for a photo library. Give 8 to 12 keywords in English from \
             the Open Images taxonomy, the surest first, in the singular: the exact sport or \
             activity, the kind of event or place, the kinds of people, the objects and clothes \
             that are clearly visible, and the kind of photograph, such as portrait or close-up. \
             One noun each, without its colour or material. No brands."
                .to_string();
        let mut fields = json!({
            KEYWORDS_FIELD: {
                "type": "array",
                "items": { "type": "string", "maxLength": LONGEST_KEYWORD },
                "maxItems": MOST_KEYWORDS
            }
        });
        let mut required = vec![KEYWORDS_FIELD.to_string()];
        if self.texts {
            prompt.push_str(&format!(
                " Then give a caption in {}: one factual sentence that says what is visible, \
                 starting with a capital letter, with no guess about who the people are and no \
                 opinion. Last, give a title in {}: 2 to 6 words that name what the photograph \
                 shows, not a sentence, with no full stop.",
                self.language, self.language
            ));
            let caption_field = format!("{CAPTION_FIELD}{}", self.language);
            fields[caption_field.as_str()] =
                json!({ "type": "string", "maxLength": LONGEST_CAPTION });
            required.push(caption_field);
            let title_field = format!("{TITLE_FIELD}{}", self.language);
            fields[title_field.as_str()] = json!({ "type": "string", "maxLength": LONGEST_TITLE });
            required.push(title_field);
        }
        let answer = self.ask(json!({
            "prompt": prompt,
            "images": [base64::engine::general_purpose::STANDARD.encode(jpeg)],
            "options": {
                // The same photo is to give the same words.
                "temperature": 0,
                "num_ctx": ROOM,
                "num_predict": LONGEST_ANSWER
            },
            "format": {
                "type": "object",
                "properties": fields,
                "required": required
            }
        }))?;
        Ok(proposal_in(&answer).map(|proposal| self.asked_for(proposal)))
    }

    /// Remembers that a title was asked for, even when none came: the same
    /// photo is not to wait for one again.
    fn asked_for(&self, mut proposal: Proposal) -> Proposal {
        if self.texts {
            proposal.title.get_or_insert_default();
        }
        proposal
    }
}

/// Where a model puts a keyword: its branch and its group.
pub type Placed = (String, Branch, String);

impl Describer {
    /// Has the model say where these keywords go in the tree, some at a
    /// time; `sorted` is handed each lot, and how many are done. The model
    /// chooses among the groups every branch has and those of `tree`. Tells
    /// whether all were sorted rather than stopped.
    pub fn sort_keywords(
        &self,
        words: &[String],
        tree: &KeywordTree,
        cancel: &AtomicBool,
        sorted: &mut dyn FnMut(usize, &[Placed]) -> Result<()>,
    ) -> Result<bool> {
        let mut choices: Vec<(String, (Branch, String))> = Vec::new();
        let mut told = String::new();
        for branch in Branch::ALL {
            let first = branch.first_groups();
            let made = tree
                .groups(branch)
                .into_iter()
                .filter(|group| !first.iter().any(|(known, _)| known == group))
                .map(|group| (group, ""));
            for (group, examples) in first.iter().copied().chain(made) {
                let choice = match group {
                    "" => branch.as_str().to_string(),
                    _ => format!("{}/{group}", branch.as_str()),
                };
                told.push_str(&format!("{choice}: {examples}\n"));
                choices.push((choice, (branch, group.to_string())));
            }
        }
        for (lot, done) in words.chunks(SORTED_AT_ONCE).zip(1..) {
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let answer = self.ask(sorting_question(lot, &choices, &told))?;
            let placed = sorting_in(&answer, lot, &choices).map_err(Error::Describing)?;
            sorted((done * SORTED_AT_ONCE).min(words.len()), &placed)?;
        }
        Ok(true)
    }

    /// A text in the language of this describer. One that is too long for
    /// the model is an error, never a text cut short.
    pub fn translate(&self, text: &str) -> Result<String> {
        self.write(
            &format!(
                "Translate this text about photographs into {}. Keep its meaning and its tone, \
                 add nothing, and leave the names of people, places and brands as they are. If \
                 it is in that language already, give it unchanged. The text:\n\n{text}",
                self.language
            ),
            json!({ "type": "string" }),
            0.0,
        )
    }

    /// The text of a post of photos, in the language of this describer, out
    /// of what is `said` of each and the name of the `album` they are in. It
    /// is about the occasion: each photo has its description already. Asked
    /// again at a `temperature` above 0, the model writes another.
    pub fn text_of_post(
        &self,
        album: Option<&str>,
        said: &[String],
        temperature: f64,
    ) -> Result<String> {
        let shown = |album: Option<&str>, photos: &str| match album {
            Some(album) => format!("Album: {album}\nPhotos: {photos}\nPost:"),
            None => format!("Photos: {photos}\nPost:"),
        };
        let examples: String = POSTS
            .iter()
            .map(|(album, photos, post)| format!("{} {post}\n\n", shown(*album, photos)))
            .collect();
        let told = told_of(said);
        let text = self.write(
            &format!(
                "Someone shares photos they took with friends and followers. Write their post in \
                 {}, as they would type it on their phone: one or two short, simple sentences \
                 about the day or the occasion, friendly. The photos are seen under the post, so \
                 do not describe them. The writer is behind the camera, not in the photos. \
                 Everyday words: no poetry, no wordplay, no big ideas about life. Do not make up \
                 events, names, places or what anyone said. No hashtag.\n\nPosts of other people \
                 about other photos, to show the tone:\n\n{examples}Now the post in {} of these \
                 photos, with nothing taken from the posts above:\n\n{}",
                self.language,
                self.language,
                shown(album, &told)
            ),
            json!({ "type": "string", "maxLength": LONGEST_CAPTION }),
            temperature,
        )?;
        // Some models quote what the writer would type.
        let quoted = text
            .strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .filter(|text| !text.is_empty() && !text.contains('"'));
        Ok(quoted.map(str::to_string).unwrap_or(text))
    }

    /// The line under the title of a memory, in the language of this
    /// describer, out of what is `said` of its photos; `when` is their
    /// dates. `None` when the model wrote too much for a line.
    pub fn line_of_memory(
        &self,
        title: &str,
        when: &str,
        said: &[String],
    ) -> Result<Option<String>> {
        let shown = |title: &str, when: &str, photos: &str| {
            format!("Title: {title}\nDates: {when}\nPhotos: {photos}\nLine:")
        };
        let examples: String = LINES
            .iter()
            .map(|(title, when, photos, line)| format!("{} {line}\n\n", shown(title, when, photos)))
            .collect();
        let line = self.write(
            &format!(
                "A photo library shows a few old photos on a card, with a title. Write in {} the \
                 small line under the title: 3 to 8 words, warm and simple, that recall what the \
                 photos show, taken together. Do not repeat the title, a name or a date. Only \
                 what is told of the photos: do not make up events, places, feelings or links \
                 between people. No poetry, no full stop, no hashtag, no emoji.\n\nLines of \
                 other cards, to show the tone:\n\n{examples}Now the line in {} of this card, \
                 with nothing taken from the cards above:\n\n{}",
                self.language,
                self.language,
                shown(title, when, &told_of(said))
            ),
            json!({ "type": "string", "maxLength": LONGEST_LINE }),
            0.0,
        )?;
        Ok(Some(line).filter(|line| line.chars().count() < LONGEST_LINE && !line.contains('\n')))
    }

    /// The page of a photo on Commons, out of its picture and of what is
    /// known of it: written in English, then put in the other `languages`,
    /// for all to say the same. What the model says when it did not answer as
    /// asked is told, for the next photo to be asked about.
    pub fn page_of_photo(
        &self,
        jpeg: &[u8],
        facts: &PhotoFacts,
        languages: &[Language],
    ) -> Result<std::result::Result<PageDraft, String>> {
        let people = facts.people.join(", ");
        let known: String = [
            ("Album", &facts.album),
            ("Place", &facts.place),
            ("People on the photo", &people),
            ("What the photographer says", &facts.caption),
        ]
        .into_iter()
        .filter(|(_, said)| !said.is_empty())
        .map(|(what, said)| format!("{what}: {said}\n"))
        .collect();
        let known = match known.is_empty() {
            true => String::new(),
            false => {
                format!(
                    "\n\nWhat is known of the photograph, and is not written on it: name the \
                 place and the people where it helps, never as something that is seen.\n{known}"
                )
            }
        };
        let prompt = format!(
            "Fill in the page of this photograph for Wikimedia Commons, the free media library of \
             Wikipedia, in English. title: 3 to 10 words that tell this photograph from others, \
             without a date. caption: one short factual sentence on what is seen. description: \
             two or three factual sentences for an encyclopaedia, with what is seen and what is \
             known. categories: 3 to 8 categories of Wikimedia Commons the photograph belongs \
             in, named as they are there: a precise noun in the plural, such as \"Acoustic \
             guitars\", \"Sushi restaurants\" or \"Women with microphones\", never one as wide as \
             \"Women\" or \"People\". subjects: 2 to 6 things clearly seen, the main one first, \
             one common noun each, in the singular: \"woman\", not \"women\"; \"plate\", not \
             \"plates\". State only what is seen or known: no \
             guess about who people are, where it is or what happens, and no opinion.{known}"
        );
        let answer = self.ask(json!({
            "prompt": prompt,
            "images": [base64::engine::general_purpose::STANDARD.encode(jpeg)],
            "options": { "temperature": 0, "num_ctx": PAGE_ROOM, "num_predict": LONGEST_PAGE },
            "format": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "maxLength": LONGEST_TITLE },
                    "caption": { "type": "string", "maxLength": LONGEST_PAGE_CAPTION },
                    "description": { "type": "string", "maxLength": LONGEST_DESCRIPTION },
                    "categories": names_asked(MOST_CATEGORIES),
                    "subjects": names_asked(MOST_SUBJECTS)
                },
                "required": ["title", "caption", "description", "categories", "subjects"]
            }
        }))?;
        let said = match answer_in(&answer) {
            Ok(said) => said,
            Err(reason) => return Ok(Err(reason)),
        };
        let (caption, description) = (text_in(&said, "caption"), text_in(&said, "description"));
        let others: Vec<&Language> = languages.iter().filter(|one| one.code != "en").collect();
        let translated = match others.is_empty() {
            true => Value::Null,
            false => match self.translate_page(&caption, &description, &others)? {
                Ok(translated) => translated,
                Err(reason) => return Ok(Err(reason)),
            },
        };
        let texts = languages
            .iter()
            .map(|language| match language.code {
                "en" => Told {
                    language: "en".to_string(),
                    caption: caption.clone(),
                    description: description.clone(),
                },
                code => Told {
                    language: code.to_string(),
                    caption: text_in(&translated, &format!("caption_in_{}", language.name)),
                    description: text_in(&translated, &format!("description_in_{}", language.name)),
                },
            })
            .filter(|told| !told.caption.is_empty())
            .collect();
        Ok(Ok(PageDraft {
            title: text_in(&said, "title"),
            texts,
            categories: names_in(&said, "categories"),
            subjects: names_in(&said, "subjects"),
        }))
    }

    /// The caption and the description of a photo in each of these languages,
    /// as fields named after them.
    fn translate_page(
        &self,
        caption: &str,
        description: &str,
        languages: &[&Language],
    ) -> Result<std::result::Result<Value, String>> {
        let names: Vec<&str> = languages.iter().map(|language| language.name).collect();
        let mut fields = serde_json::Map::new();
        for name in &names {
            for (what, longest) in [
                // Other languages take more letters than English.
                ("caption", LONGEST_PAGE_CAPTION * 5 / 4),
                ("description", LONGEST_DESCRIPTION * 3 / 2),
            ] {
                fields.insert(
                    format!("{what}_in_{name}"),
                    json!({ "type": "string", "maxLength": longest }),
                );
            }
        }
        let required: Vec<&String> = fields.keys().collect();
        let format = json!({ "type": "object", "properties": fields, "required": required });
        let answer = self.ask(json!({
            "prompt": format!(
                "Translate the caption and the description of a photograph into {}. Keep their \
                 meaning, add nothing, and leave the names of people, places and brands as they \
                 are.\n\nCaption: {caption}\nDescription: {description}",
                names.join(", ")
            ),
            "options": { "temperature": 0, "num_ctx": PAGE_ROOM, "num_predict": LONGEST_PAGE },
            "format": format
        }))?;
        Ok(answer_in(&answer))
    }

    /// Has the model write one text in the language of this describer, of
    /// this kind: the higher the temperature, the less it writes the same
    /// twice; at 0 it always does.
    fn write(&self, prompt: &str, kind: Value, temperature: f64) -> Result<String> {
        let field = format!("{TEXT_FIELD}{}", self.language);
        let answer = self.ask(json!({
            "prompt": prompt,
            "options": {
                "temperature": temperature,
                "num_ctx": ROOM,
                "num_predict": LONGEST_TEXT
            },
            "format": {
                "type": "object",
                "properties": { field.as_str(): kind },
                "required": [field]
            }
        }))?;
        let said: Value = serde_json::from_str(answer["response"].as_str().unwrap_or_default())
            .map_err(|error| {
                Error::Describing(format!("the model did not answer as asked: {error}"))
            })?;
        match said[field.as_str()].as_str().map(str::trim) {
            Some(text) if !text.is_empty() => Ok(text.to_string()),
            _ => Err(Error::Describing("the model wrote nothing".to_string())),
        }
    }

    /// Asks the model something, and waits for its whole answer.
    pub(crate) fn ask(&self, question: Value) -> Result<Value> {
        self.send(question, false)?.read_json().map_err(failed)
    }

    /// Asks the model for a text, read as it is written: `None` once
    /// `cancel` is set, which stops the model too.
    /// Asks a question about a photo, given as a JPEG. With `answers`, the
    /// model gives one of them, as it is written there. `None` once `cancel`
    /// is set.
    pub(crate) fn ask_about(
        &self,
        jpeg: &[u8],
        question: &str,
        answers: &[String],
        cancel: &AtomicBool,
    ) -> Result<Option<String>> {
        let how = match answers {
            [] => "Answer with nothing but what is asked for, in the language of the question."
                .to_string(),
            answers => format!("Choose one of these answers: {}.", json!(answers)),
        };
        let mut asked = json!({
            "prompt": format!("{question}\n\n{how}"),
            "images": [base64::engine::general_purpose::STANDARD.encode(jpeg)],
            "options": { "temperature": 0, "num_ctx": ROOM, "num_predict": LONGEST_ANSWER }
        });
        if !answers.is_empty() {
            asked["format"] = json!({
                "type": "object",
                "properties": { "answer": { "type": "string", "enum": answers } },
                "required": ["answer"]
            });
        }
        let Some(answer) = self.ask_until(asked, cancel)? else {
            return Ok(None);
        };
        if answers.is_empty() {
            return Ok(Some(answer.trim().to_string()));
        }
        let given = serde_json::from_str::<Value>(&answer).ok();
        let given = given.and_then(|given| given["answer"].as_str().map(str::to_string));
        match given.filter(|given| answers.contains(given)) {
            Some(given) => Ok(Some(given)),
            None => Err(Error::Describing(
                "the model gave none of the answers of the list".to_string(),
            )),
        }
    }

    pub(crate) fn ask_until(&self, question: Value, cancel: &AtomicBool) -> Result<Option<String>> {
        let written = self.send(question, true)?;
        let mut text = String::new();
        for line in BufReader::new(written.into_reader()).lines() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let part: Value = serde_json::from_str(&line.map_err(broken)?).map_err(broken)?;
            if let Some(error) = part["error"].as_str() {
                return Err(Error::Describing(error.to_string()));
            }
            text.push_str(part["response"].as_str().unwrap_or_default());
        }
        Ok(Some(text))
    }

    fn send(&self, mut question: Value, in_parts: bool) -> Result<ureq::Body> {
        question["model"] = json!(self.model);
        question["stream"] = json!(in_parts);
        // A model that can think first would take its answer's room.
        question["think"] = json!(false);
        question["keep_alive"] = json!(KEPT_READY);
        let answer = self
            .agent
            .post(format!("{}/api/generate", self.address))
            .send_json(question)
            .map_err(|error| match error {
                ureq::Error::StatusCode(404) => {
                    broken(format!("the model “{}” is not installed", self.model))
                }
                other => failed(other),
            })?;
        Ok(answer.into_body())
    }
}

/// A list of short names to ask a model for, `most` at most.
fn names_asked(most: usize) -> Value {
    json!({
        "type": "array",
        "items": { "type": "string", "maxLength": 2 * LONGEST_KEYWORD },
        "maxItems": most
    })
}

/// What the model answered, itself JSON.
pub(crate) fn answer_in(answer: &Value) -> std::result::Result<Value, String> {
    serde_json::from_str(answer["response"].as_str().unwrap_or_default())
        .map_err(|error| format!("the model did not answer as asked: {error}"))
}

fn text_in(said: &Value, field: &str) -> String {
    let text = said[field].as_str().unwrap_or_default();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The names of a list, each once.
fn names_in(said: &Value, field: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in said[field].as_array().into_iter().flatten() {
        let name = name.as_str().unwrap_or_default().trim().to_string();
        if !name.is_empty() && !names.iter().any(|known| same_word(known, &name)) {
            names.push(name);
        }
    }
    names
}

/// What is said of photos, as much of it as a model is told: the first tell
/// enough, and Ollama would drop the instructions of a question that is too
/// long.
fn told_of(said: &[String]) -> String {
    let mut told = String::new();
    for said in said {
        if told.chars().count() + said.chars().count() > MOST_SAID {
            break;
        }
        told.push_str(said);
        told.push(' ');
    }
    told.trim_end().to_string()
}

/// The question about some keywords. Its answer has a line for each, to be
/// filled with one of the choices: a model left to write the keywords itself
/// forgets some and loses count.
fn sorting_question(words: &[String], choices: &[(String, (Branch, String))], told: &str) -> Value {
    let names: Vec<&str> = choices.iter().map(|(choice, _)| choice.as_str()).collect();
    let lines: serde_json::Map<String, Value> = words
        .iter()
        .map(|word| (word.clone(), json!({ "type": "string", "enum": names })))
        .collect();
    json!({
        "prompt": format!(
            "Categories:\n{told}\nGive the category of each of these words, as JSON: {}",
            words.join(", ")
        ),
        "options": {
            "temperature": 0,
            "num_ctx": ROOM,
            "num_predict": LONGEST_SORTING
        },
        "format": { "type": "object", "properties": lines, "required": words }
    })
}

/// Where the model puts each of `words`, in the answer of Ollama; unsorted
/// for those it left out.
fn sorting_in(
    answer: &Value,
    words: &[String],
    choices: &[(String, (Branch, String))],
) -> std::result::Result<Vec<Placed>, String> {
    let text = answer["response"]
        .as_str()
        .ok_or("the answer holds no text of the model")?;
    let said: Value = serde_json::from_str(text)
        .map_err(|error| format!("the model did not answer as asked: {error}"))?;
    Ok(words
        .iter()
        .map(|word| {
            let chosen = said[word.as_str()].as_str();
            let (branch, group) = choices
                .iter()
                .find(|(choice, _)| Some(choice.as_str()) == chosen)
                .map_or((Branch::Unsorted, String::new()), |(_, place)| {
                    place.clone()
                });
            (word.clone(), branch, group)
        })
        .collect())
}

/// A photo of an album that could not be described, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotDescribed {
    pub name: String,
    pub reason: String,
}

/// The photos of an album a model may write something of: among `stems`
/// when given, those with a field open to a model (see
/// [`open_to_a_model`]); otherwise those no model was asked about yet and
/// that lack a title, a caption or keywords, with those a model was asked
/// for keywords only, or before it was asked for titles. Without `texts`,
/// a title or a caption is no reason to ask.
pub fn photos_to_describe(
    album_dir: &Path,
    stems: Option<&[String]>,
    texts: bool,
) -> Result<Vec<String>> {
    let folder = FolderDb::open_or_create(album_dir)?;
    let described = folder.described()?;
    let mut waiting = Vec::new();
    for stem in folder.photo_stems()? {
        if stems.is_some_and(|stems| {
            !stems
                .iter()
                .any(|wanted| wanted.eq_ignore_ascii_case(&stem))
        }) {
            continue;
        }
        let before = described
            .iter()
            .find(|(described, _)| *described == stem)
            .map(|(_, before)| before);
        let said = folder.annotations_of(&stem)?;
        let only_keywords = before.is_some_and(|before| {
            before.caption.is_empty() && !before.keywords.is_empty() && said.caption.is_empty()
        });
        let no_title = before.is_some_and(|before| before.title.is_none() && said.title.is_empty());
        if stems.is_none() && before.is_some() && !(texts && (only_keywords || no_title)) {
            continue;
        }
        let open = open_to_a_model(&said, before);
        if (texts && (open.title || open.caption)) || open.keywords {
            waiting.push(stem);
        }
    }
    Ok(waiting)
}

/// Those of `stems` that no model was asked about yet and that lack a
/// title, a caption or keywords, as [`photos_to_describe`] tells them.
pub fn photos_never_described(
    album_dir: &Path,
    stems: &[String],
    texts: bool,
) -> Result<Vec<String>> {
    let mut waiting = photos_to_describe(album_dir, None, texts)?;
    waiting.retain(|stem| stems.iter().any(|named| named.eq_ignore_ascii_case(stem)));
    Ok(waiting)
}

/// Takes away what a model wrote of the photos of an album, of those named
/// in `stems` when given, and forgets they were described: a title and a
/// caption still as the model wrote them, and keywords that are all its own. What the user
/// typed or changed stays.
pub fn erase_described(album_dir: &Path, stems: Option<&[String]>) -> Result<()> {
    let mut folder = FolderDb::open_or_create(album_dir)?;
    for (stem, wrote) in folder.described()? {
        if stems.is_some_and(|stems| !stems.iter().any(|named| named.eq_ignore_ascii_case(&stem))) {
            continue;
        }
        let said = folder.annotations_of(&stem)?;
        let change = Change {
            title: wrote.wrote_title_of(&said).then(String::new),
            caption: wrote.wrote_caption_of(&said).then(String::new),
            remove_keywords: match wrote.wrote_keywords_of(&said) {
                true => said.keywords.clone(),
                false => Vec::new(),
            },
            ..Change::default()
        };
        let wanted = change.applied_to(&said);
        if wanted != said {
            write_sidecar(&album_dir.join(sidecar_name(&stem)), &wanted)?;
            folder.take_sidecar(&stem)?;
        }
        folder.forget_described(&stem)?;
    }
    // The album says less than it did: the master is to read it again.
    folder.write_manifest_and_state()?;
    Ok(())
}

/// The photos to ask a model about, by their place in `photos`: each
/// group of photos that look alike within `limit` bits together, the
/// sharpest first, and every other photo alone. A photo that was not
/// measured is like no other. The groups come in the order of their first
/// photo.
fn sharing(photos: &[Option<&Measures>], limit: Option<u32>) -> Vec<Vec<usize>> {
    let measured: Vec<(usize, &Measures)> = photos
        .iter()
        .enumerate()
        .filter_map(|(place, measures)| measures.map(|measures| (place, measures)))
        .collect();
    let fingerprints: Vec<[u8; 32]> = measured
        .iter()
        .map(|(_, measures)| measures.fingerprint)
        .collect();
    let mut together: Vec<Vec<usize>> = limit
        .map(|limit| alike_groups(&fingerprints, limit))
        .unwrap_or_default()
        .into_iter()
        .map(|group| group.into_iter().map(|among| measured[among].0).collect())
        .collect();
    let grouped: Vec<usize> = together.iter().flatten().copied().collect();
    together.extend(
        (0..photos.len())
            .filter(|place| !grouped.contains(place))
            .map(|place| vec![place]),
    );
    together.sort_by_key(|group| group[0]);
    for group in &mut together {
        let sharpness = |place: &usize| photos[*place].map_or(0.0, |measures| measures.sharpness);
        // Stable: of photos as sharp as each other, the first stays first.
        group.sort_by(|a, b| sharpness(b).total_cmp(&sharpness(a)));
    }
    together
}

/// The picture of a file to show a model, as a JPEG. `None` for a video, and
/// for what holds no picture rangée can read.
pub(crate) fn picture_in(path: &Path) -> Result<Option<Vec<u8>>> {
    let Some(picture) = picture_within(path, EDGE)? else {
        return Ok(None);
    };
    let jpeg = encoded_small(&picture).map_err(|reason| Error::Picture {
        path: path.to_path_buf(),
        reason,
    })?;
    Ok(Some(jpeg))
}

/// The picture to show a model for a group of photos that share a
/// description: of the first that gives one, as a JPEG. With it, the files
/// that could not be read.
pub(crate) fn picture_of(
    album_dir: &Path,
    photos: &[Vec<FileRecord>],
    group: &[usize],
) -> Result<(Option<Vec<u8>>, Vec<NotDescribed>)> {
    let mut unreadable = Vec::new();
    for file in group.iter().flat_map(|place| &photos[*place]) {
        let path = album_dir.join(&file.name);
        match picture_in(&path) {
            Ok(Some(jpeg)) => return Ok((Some(jpeg), unreadable)),
            Ok(None) => {}
            Err(Error::Picture { reason, .. }) => unreadable.push(NotDescribed {
                name: file.name.clone(),
                reason,
            }),
            Err(error) => return Err(error),
        }
    }
    Ok((None, unreadable))
}

/// Asks the model what each of the photos of an album named in `stems`
/// shows, on the JPEG of each or failing that on its HEIF or raw file,
/// and writes what it proposes where the photo is open to it: in its XMP
/// file, and the album follows. Photos that share a description (see
/// [`Describer::sharing_between_alike`]) are asked about once, on the
/// sharpest that gives a picture. `on_photo` is told, after each photo,
/// how many were looked at. Returns the photos nothing could be written
/// of; stopping early is not an error, Ollama not answering is one.
pub fn describe_photos(
    album_dir: &Path,
    stems: &[String],
    describer: &Describer,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Vec<NotDescribed>> {
    let mut folder = FolderDb::open_or_create(album_dir)?;
    let photos: Vec<_> = folder
        .files_by_photo()?
        .into_iter()
        .filter(|photo| {
            stems
                .iter()
                .any(|wanted| wanted.eq_ignore_ascii_case(&photo[0].stem))
        })
        .collect();
    let measured = folder.measures()?;
    let measures: Vec<Option<&Measures>> = photos
        .iter()
        .map(|photo| {
            measured
                .iter()
                .find(|(stem, _)| *stem == photo[0].stem)
                .map(|(_, measures)| measures)
        })
        .collect();
    let mut not_described = Vec::new();
    let mut looked_at = 0;
    let groups = sharing(&measures, describer.alike_limit);
    // The next picture is made ready while the model looks at this one. No
    // more than one waits: it is handed over, not stored.
    let (ready, pictures) = sync_channel(0);
    let outcome = thread::scope(|scope| {
        let (photos, groups) = (&photos, &groups);
        scope.spawn(move || {
            for group in groups {
                // Nobody waits for the pictures any more: it ended early.
                if ready.send(picture_of(album_dir, photos, group)).is_err() {
                    return;
                }
            }
        });
        // Taken in here, to be let go when this ends: the thread that makes
        // the pictures then ends too.
        let pictures = pictures;
        for (group, picture) in groups.iter().zip(pictures.iter()) {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let (jpeg, unreadable) = picture?;
            not_described.extend(unreadable);
            let proposal = match &jpeg {
                Some(jpeg) => describer.describe(jpeg)?,
                // Nothing to show a model: remembered, not to try again.
                None => Ok(describer.asked_for(Proposal::default())),
            };
            for place in group {
                let stem = &photos[*place][0].stem;
                match &proposal {
                    Ok(proposal) => {
                        // Read once the model answered, which takes a
                        // while: what the user typed meanwhile is theirs.
                        let said = folder.annotations_of(stem)?;
                        let before = folder.described_of(stem)?;
                        let (change, wrote) =
                            filling(&said, before.as_ref(), describer.model(), proposal);
                        let wanted = change.applied_to(&said);
                        if wanted != said {
                            write_sidecar(&album_dir.join(sidecar_name(stem)), &wanted)?;
                            folder.take_sidecar(stem)?;
                        }
                        folder.set_described(stem, &wrote)?;
                    }
                    Err(reason) => not_described.push(NotDescribed {
                        name: stem.clone(),
                        reason: reason.clone(),
                    }),
                }
                looked_at += 1;
                on_photo(looked_at);
            }
        }
        Ok(())
    });
    // The album says more than it did, also when it stopped on an error:
    // the master is to read it again.
    if looked_at > 0 {
        folder.write_manifest_and_state()?;
    }
    outcome.map(|()| not_described)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(fingerprint: u8, sharpness: f64) -> Measures {
        Measures {
            sharpness,
            sharpest_areas: 0.0,
            blown: 0.0,
            crushed: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            fingerprint: [fingerprint; 32],
            face: None,
            face_parts: Vec::new(),
            grain: None,
            leans: None,
        }
    }

    #[test]
    fn photos_that_look_alike_are_asked_about_once_on_the_sharpest() {
        let (blurred, other, sharp, twin) = (
            measured(0x00, 1.0),
            measured(0xff, 5.0),
            measured(0x00, 9.0),
            measured(0x00, 9.0),
        );
        // The third is not measured: it is like no other.
        let photos = [
            Some(&blurred),
            Some(&other),
            None,
            Some(&sharp),
            Some(&twin),
        ];
        assert_eq!(
            sharing(&photos, Some(10)),
            [vec![3, 4, 0], vec![1], vec![2]]
        );
        // Unless photos share nothing: each is asked about.
        assert_eq!(
            sharing(&photos, None),
            [vec![0], vec![1], vec![2], vec![3], vec![4]]
        );
        assert_eq!(sharing(&[], Some(10)), [] as [Vec<usize>; 0]);
    }

    fn said(caption: &str, keywords: &[&str]) -> Annotations {
        Annotations {
            caption: caption.to_string(),
            keywords: keywords.iter().map(|word| word.to_string()).collect(),
            ..Annotations::default()
        }
    }

    fn proposal(caption: &str, keywords: &[&str]) -> Proposal {
        Proposal {
            title: None,
            caption: caption.to_string(),
            keywords: keywords.iter().map(|word| word.to_string()).collect(),
        }
    }

    #[test]
    fn a_proposal_fills_what_is_empty_and_nothing_else() {
        let new = proposal("Two women at a table.", &["women", "table"]);

        let (change, wrote) = filling(&said("", &[]), None, "seer", &new);
        assert_eq!(
            change.applied_to(&said("", &[])),
            said("Two women at a table.", &["women", "table"])
        );
        assert_eq!(wrote.caption, "Two women at a table.");
        assert_eq!(wrote.keywords, ["women", "table"]);
        assert_eq!(wrote.model, "seer");

        // A caption of the user stays; the empty keywords are filled.
        let typed = said("Lunch with Sarah", &[]);
        let (change, wrote) = filling(&typed, None, "seer", &new);
        assert_eq!(
            change.applied_to(&typed),
            said("Lunch with Sarah", &["women", "table"])
        );
        assert_eq!(wrote.caption, "");

        // Keywords of the user stay; nothing is added to them.
        let typed = said("", &["Paris"]);
        let (change, wrote) = filling(&typed, None, "seer", &new);
        assert_eq!(
            change.applied_to(&typed),
            said("Two women at a table.", &["Paris"])
        );
        assert!(wrote.keywords.is_empty());

        // Both typed: nothing changes.
        let typed = said("Lunch with Sarah", &["Paris"]);
        let (change, _) = filling(&typed, None, "seer", &new);
        assert_eq!(change.applied_to(&typed), typed);
        let open = open_to_a_model(&typed, None);
        assert_eq!((open.caption, open.keywords), (false, false));
    }

    #[test]
    fn a_title_is_proposed_as_a_caption_is_and_that_none_was_asked_for_is_known() {
        let new = Proposal {
            title: Some("Lunch in Rome".to_string()),
            ..proposal("", &[])
        };
        let titled = |title: &str| Annotations {
            title: title.to_string(),
            ..Annotations::default()
        };

        let (change, wrote) = filling(&titled(""), None, "seer", &new);
        assert_eq!(change.applied_to(&titled("")), titled("Lunch in Rome"));
        assert_eq!(wrote.title.as_deref(), Some("Lunch in Rome"));
        assert!(wrote.shows_in(&titled("Lunch in Rome")));

        // Written again while it is the model's, and never once typed.
        let other = Proposal {
            title: Some("Two friends".to_string()),
            ..proposal("", &[])
        };
        let (change, _) = filling(&titled("Lunch in Rome"), Some(&wrote), "other", &other);
        assert_eq!(change.title.as_deref(), Some("Two friends"));
        let (change, theirs) = filling(&titled("Sarah"), Some(&wrote), "other", &other);
        assert_eq!(change.title, None);
        assert_eq!(theirs.title.as_deref(), Some(""));

        // Asked for keywords only, the title there is still the model's.
        let keywords = proposal("", &["table"]);
        let (_, still) = filling(&titled("Lunch in Rome"), Some(&wrote), "seer", &keywords);
        assert_eq!(still.title, wrote.title);
        assert_eq!(filling(&titled(""), None, "seer", &keywords).1.title, None);
    }

    #[test]
    fn what_a_model_wrote_is_written_again_unless_the_user_changed_it() {
        let before = Described {
            model: "seer".to_string(),
            title: None,
            caption: "A woman.".to_string(),
            keywords: vec!["woman".to_string(), "sweater".to_string()],
        };
        let new = proposal("Two women at a table.", &["women", "table"]);

        // Untouched since: all of it is replaced.
        let untouched = said("A woman.", &["woman", "sweater"]);
        assert!(before.shows_in(&untouched));
        let (change, wrote) = filling(&untouched, Some(&before), "other", &new);
        assert_eq!(
            change.applied_to(&untouched),
            said("Two women at a table.", &["women", "table"])
        );
        assert_eq!(wrote.model, "other");

        // A keyword taken away by the user: the rest is still the model's.
        let fewer = said("A woman.", &["Woman"]);
        let (change, _) = filling(&fewer, Some(&before), "other", &new);
        assert_eq!(change.applied_to(&fewer).keywords, ["women", "table"]);

        // The caption rewritten and a keyword added by the user: both are
        // theirs now.
        let theirs = said("Sarah.", &["woman", "sweater", "Paris"]);
        assert!(!before.shows_in(&theirs));
        let (change, wrote) = filling(&theirs, Some(&before), "other", &new);
        assert_eq!(change.applied_to(&theirs), theirs);
        assert_eq!((wrote.caption.as_str(), wrote.keywords.len()), ("", 0));
    }

    #[test]
    fn the_keywords_of_a_model_are_words_of_the_list_each_once() {
        let answer = json!({ "response": r#"{ "sentence_in_French": " two women at a table ",
            "title_in_French": " Lunch in Rome. ",
            "keywords_in_English": ["Women", "table", "woman", " ", "lanyard", "TABLES", "wooden floor",
                         "floor"] }"# });
        let proposal = proposal_in(&answer).unwrap();
        assert_eq!(proposal.title.as_deref(), Some("Lunch in Rome"));
        assert_eq!(proposal.caption, "two women at a table");
        assert_eq!(proposal.keywords, ["woman", "table", "floor"]);
    }

    #[test]
    fn an_answer_that_is_not_as_asked_is_refused() {
        assert!(proposal_in(&json!({ "error": "no such model" })).is_err());
        assert!(proposal_in(&json!({ "response": "Here is a photo of" })).is_err());
    }
}
