//! Captions and keywords proposed by a vision model, asked through Ollama
//! (<https://ollama.com>) at an address the user sets: the program that
//! runs the model, on this computer unless they say otherwise. A proposal
//! only fills what the user left empty, and Rangée remembers what it
//! wrote, to tell it from what they typed and to write it again with
//! another model.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};

use crate::albums::Change;
use crate::folder_db::FolderDb;
use crate::thumbs::{encoded, picture_within};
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
const MOST_KEYWORDS: usize = 10;

/// What a model says of a photo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proposal {
    pub caption: String,
    pub keywords: Vec<String>,
}

/// What a model wrote in the caption and the keywords of a photo; empty
/// where it wrote nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Described {
    pub model: String,
    pub caption: String,
    pub keywords: Vec<String>,
}

fn same_word(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Described {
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
        self.wrote_caption_of(said) || self.wrote_keywords_of(said)
    }
}

/// Which of the caption and the keywords of a photo a model may write:
/// each when it is empty, or still as a model wrote it.
pub fn open_to_a_model(said: &Annotations, before: Option<&Described>) -> (bool, bool) {
    (
        said.caption.is_empty() || before.is_some_and(|before| before.wrote_caption_of(said)),
        said.keywords.is_empty() || before.is_some_and(|before| before.wrote_keywords_of(said)),
    )
}

/// What a proposal changes in what is said of a photo, and what the model
/// will then have written there. What the user typed is never replaced.
pub fn filling(
    said: &Annotations,
    before: Option<&Described>,
    model: &str,
    proposal: &Proposal,
) -> (Change, Described) {
    let (caption, keywords) = open_to_a_model(said, before);
    let caption = caption && !proposal.caption.is_empty();
    let keywords = keywords && !proposal.keywords.is_empty();
    let change = Change {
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
        caption: match caption {
            true => proposal.caption.clone(),
            false => String::new(),
        },
        keywords: change.add_keywords.clone(),
    };
    (change, wrote)
}

/// The proposal in the answer of Ollama: the text of the model, itself
/// JSON. Keywords come in lowercase, each once, the first ones only.
pub fn proposal_in(answer: &Value) -> std::result::Result<Proposal, String> {
    let text = answer["response"]
        .as_str()
        .ok_or("the answer holds no text of the model")?;
    let said: Value = serde_json::from_str(text)
        .map_err(|error| format!("the model did not answer as asked: {error}"))?;
    let mut keywords: Vec<String> = Vec::new();
    for word in said["keywords"].as_array().into_iter().flatten() {
        let word = word.as_str().unwrap_or_default().trim().to_lowercase();
        if !word.is_empty() && !keywords.contains(&word) && keywords.len() < MOST_KEYWORDS {
            keywords.push(word);
        }
    }
    Ok(Proposal {
        caption: said["caption"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string(),
        keywords,
    })
}

fn failed(error: ureq::Error) -> Error {
    Error::Describing(error.to_string())
}

/// The models Ollama holds at `address` that can look at a picture,
/// sorted by name.
pub fn vision_models(address: &str) -> Result<Vec<String>> {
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
    let mut models = Vec::new();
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
        let sees = about["capabilities"]
            .as_array()
            .is_some_and(|able| able.iter().any(|able| able == "vision"));
        if sees {
            models.push(name.to_string());
        }
    }
    models.sort();
    Ok(models)
}

/// Asks one model of Ollama what photos show.
pub struct Describer {
    agent: ureq::Agent,
    address: String,
    model: String,
    language: String,
}

impl Describer {
    /// `language` is the one the model is asked to write in, by its
    /// English name.
    pub fn new(address: &str, model: &str, language: &str) -> Describer {
        Describer {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(TIMEOUT))
                .build()
                .into(),
            address: address.trim_end_matches('/').to_string(),
            model: model.to_string(),
            language: language.to_string(),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// What the model says of a picture, sent as a JPEG.
    fn describe(&self, jpeg: &[u8]) -> Result<std::result::Result<Proposal, String>> {
        let prompt = format!(
            "Describe this photograph for a photo library. Answer in {}. Give a caption: one \
             factual sentence that says what is visible, starting with a capital letter, with no \
             guess about who the people are and no opinion. Give 5 to 10 keywords, each of one or \
             two words, each different, naming what is visible.",
            self.language
        );
        let answer: Value = self
            .agent
            .post(format!("{}/api/generate", self.address))
            .send_json(json!({
                "model": self.model,
                "prompt": prompt,
                "images": [base64::engine::general_purpose::STANDARD.encode(jpeg)],
                "stream": false,
                // The same photo is to give the same words.
                "options": { "temperature": 0 },
                "format": {
                    "type": "object",
                    "properties": {
                        "caption": { "type": "string" },
                        "keywords": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["caption", "keywords"]
                }
            }))
            .map_err(failed)?
            .body_mut()
            .read_json()
            .map_err(failed)?;
        Ok(proposal_in(&answer))
    }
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
/// that lack a caption or keywords.
pub fn photos_to_describe(album_dir: &Path, stems: Option<&[String]>) -> Result<Vec<String>> {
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
        if stems.is_none() && before.is_some() {
            continue;
        }
        let (caption, keywords) = open_to_a_model(&folder.annotations_of(&stem)?, before);
        if caption || keywords {
            waiting.push(stem);
        }
    }
    Ok(waiting)
}

/// Asks the model what each of the photos of an album named in `stems`
/// shows, on the JPEG of each or failing that on its HEIF or raw file,
/// and writes what it proposes where the photo is open to it: in its XMP
/// file, and the album follows. `on_photo` is told, after each photo, how
/// many were looked at. Returns the photos nothing could be written of;
/// stopping early is not an error, Ollama not answering is one.
pub fn describe_photos(
    album_dir: &Path,
    stems: &[String],
    describer: &Describer,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Vec<NotDescribed>> {
    let mut folder = FolderDb::open_or_create(album_dir)?;
    let photos = folder.files_by_photo()?;
    let mut not_described = Vec::new();
    let mut looked_at = 0;
    let outcome = (|| {
        for photo in &photos {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let stem = &photo[0].stem;
            if !stems.iter().any(|wanted| wanted.eq_ignore_ascii_case(stem)) {
                continue;
            }
            let mut jpeg = None;
            for file in photo {
                let path = album_dir.join(&file.name);
                match picture_within(&path, EDGE) {
                    Ok(Some(picture)) => {
                        jpeg = Some(encoded(&picture).map_err(|reason| Error::Picture {
                            path: path.clone(),
                            reason,
                        })?);
                        break;
                    }
                    Ok(None) => {}
                    Err(Error::Picture { reason, .. }) => not_described.push(NotDescribed {
                        name: file.name.clone(),
                        reason,
                    }),
                    Err(error) => return Err(error),
                }
            }
            let proposal = match &jpeg {
                Some(jpeg) => describer.describe(jpeg)?,
                // Nothing to show a model: remembered, not to try again.
                None => Ok(Proposal::default()),
            };
            // Read once the model answered, which takes a while: what the
            // user typed meanwhile is theirs.
            let said = folder.annotations_of(stem)?;
            let before = folder.described_of(stem)?;
            match proposal {
                Ok(proposal) => {
                    let (change, wrote) =
                        filling(&said, before.as_ref(), describer.model(), &proposal);
                    let wanted = change.applied_to(&said);
                    if wanted != said {
                        write_sidecar(&album_dir.join(sidecar_name(stem)), &wanted)?;
                        folder.take_sidecar(stem)?;
                    }
                    folder.set_described(stem, &wrote)?;
                }
                Err(reason) => not_described.push(NotDescribed {
                    name: stem.clone(),
                    reason,
                }),
            }
            looked_at += 1;
            on_photo(looked_at);
        }
        Ok(())
    })();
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

    fn said(caption: &str, keywords: &[&str]) -> Annotations {
        Annotations {
            caption: caption.to_string(),
            keywords: keywords.iter().map(|word| word.to_string()).collect(),
            ..Annotations::default()
        }
    }

    fn proposal(caption: &str, keywords: &[&str]) -> Proposal {
        Proposal {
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
        assert_eq!(open_to_a_model(&typed, None), (false, false));
    }

    #[test]
    fn what_a_model_wrote_is_written_again_unless_the_user_changed_it() {
        let before = Described {
            model: "seer".to_string(),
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
    fn the_keywords_of_a_model_are_cleaned() {
        let answer = json!({ "response": r#"{ "caption": " two women at a table ",
            "keywords": ["Women", "table", "women", " ", "room", "TABLE", "a", "b", "c", "d",
                         "e", "f", "g", "h"] }"# });
        let proposal = proposal_in(&answer).unwrap();
        assert_eq!(proposal.caption, "two women at a table");
        assert_eq!(
            proposal.keywords,
            ["women", "table", "room", "a", "b", "c", "d", "e", "f", "g"]
        );
    }

    #[test]
    fn an_answer_that_is_not_as_asked_is_refused() {
        assert!(proposal_in(&json!({ "error": "no such model" })).is_err());
        assert!(proposal_in(&json!({ "response": "Here is a photo of" })).is_err());
    }
}
