//! What a model proposes for the pages of the photos of an album on
//! Wikimedia Commons: a title, texts, categories that are there and subjects
//! of Wikidata. It is kept beside the photos for the user to read, correct
//! and confirm: nothing is shared here.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use crate::Result;
use crate::commons::{Found, Lookup, Site, Told};
use crate::describe::{Describer, Language, NotDescribed, PhotoFacts, picture_of};
use crate::folder_db::FolderDb;

/// What was proposed for a photo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proposed {
    /// The model that wrote it.
    pub model: String,
    pub title: String,
    pub texts: Vec<Told>,
    pub categories: Vec<Found>,
    /// Those the user is to confirm.
    pub subjects: Vec<Found>,
}

fn found_to_value(found: &[Found]) -> Value {
    found
        .iter()
        .map(|one| json!({ "id": one.id, "name": one.name, "what": one.what }))
        .collect()
}

fn text_at(value: &Value, name: &str) -> Option<String> {
    value[name].as_str().map(str::to_string)
}

fn found_in(value: &Value) -> Option<Vec<Found>> {
    let one = |value: &Value| {
        Some(Found {
            id: text_at(value, "id")?,
            name: text_at(value, "name")?,
            what: text_at(value, "what")?,
        })
    };
    value.as_array()?.iter().map(one).collect()
}

impl Proposed {
    /// All but the model, as it is kept.
    pub(crate) fn to_text(&self) -> String {
        let texts: Value = self
            .texts
            .iter()
            .map(|told| {
                json!({
                    "language": told.language,
                    "caption": told.caption,
                    "description": told.description,
                })
            })
            .collect();
        json!({
            "title": self.title,
            "texts": texts,
            "categories": found_to_value(&self.categories),
            "subjects": found_to_value(&self.subjects),
        })
        .to_string()
    }

    /// `None` for a text that [`Self::to_text`] did not write.
    pub(crate) fn from_text(model: String, text: &str) -> Option<Proposed> {
        let kept: Value = serde_json::from_str(text).ok()?;
        let told = |value: &Value| {
            Some(Told {
                language: text_at(value, "language")?,
                caption: text_at(value, "caption")?,
                description: text_at(value, "description")?,
            })
        };
        Some(Proposed {
            model,
            title: text_at(&kept, "title")?,
            texts: kept["texts"]
                .as_array()?
                .iter()
                .map(told)
                .collect::<Option<_>>()?,
            categories: found_in(&kept["categories"])?,
            subjects: found_in(&kept["subjects"])?,
        })
    }
}

/// The photos of an album nothing was proposed for yet.
fn waiting(folder: &FolderDb) -> Result<Vec<String>> {
    let done = folder.commons_fields()?;
    let mut stems = folder.photo_stems()?;
    stems.retain(|stem| !done.iter().any(|(known, _)| known == stem));
    Ok(stems)
}

/// Whether an album is for Commons and holds photos nothing was proposed for.
pub fn lacks_fields(album_dir: &Path) -> Result<bool> {
    let folder = FolderDb::open_or_create(album_dir)?;
    Ok(folder.is_for_commons()? && !waiting(&folder)?.is_empty())
}

/// Erases what was proposed for the photos of an album, of those in `stems`
/// when given.
pub fn erase_fields(album_dir: &Path, stems: Option<&[String]>) -> Result<()> {
    let folder = FolderDb::open_or_create(album_dir)?;
    for (stem, _) in folder.commons_fields()? {
        if stems.is_none_or(|stems| stems.iter().any(|named| named.eq_ignore_ascii_case(&stem))) {
            folder.forget_commons_fields(&stem)?;
        }
    }
    folder.write_manifest_and_state()?;
    Ok(())
}

/// What it takes to propose fields.
pub struct Filler {
    pub describer: Describer,
    /// Those the texts are to be in.
    pub languages: Vec<Language>,
    /// The code of the one subjects are told in.
    pub told_in: &'static str,
    pub site: Site,
}

/// Whether a text holds the name of one of these people.
fn names_someone(text: &str, people: &[String]) -> bool {
    let text = format!(" {} ", text.to_lowercase());
    people
        .iter()
        .any(|person| text.contains(&format!(" {} ", person.to_lowercase())))
}

impl Filler {
    /// Has the model propose the fields of the photos of an album that have
    /// none, and keeps what of it Commons and Wikidata know. They get the names
    /// of the categories and subjects, never those of the people named on the
    /// photos. `place_of` tells where a photo was taken. `on_photo` is told,
    /// after each photo, how many were looked at, and how many there are.
    /// Returns the photos nothing could be proposed for; stopping early is not
    /// an error, Ollama or Wikimedia not answering is one.
    pub fn fill(
        &self,
        album_dir: &Path,
        album: Option<&str>,
        place_of: &dyn Fn(&str) -> Result<String>,
        cancel: &AtomicBool,
        on_photo: &mut dyn FnMut(usize, usize),
    ) -> Result<Vec<NotDescribed>> {
        let folder = FolderDb::open_or_create(album_dir)?;
        let stems = waiting(&folder)?;
        let photos = folder.files_by_photo()?;
        let lookup = Lookup::new(self.site.clone());
        // Photos of one album show the same things: each is asked about once.
        let mut categories: HashMap<String, Option<Found>> = HashMap::new();
        let mut subjects: HashMap<String, Option<Found>> = HashMap::new();
        let mut not_filled = Vec::new();
        let mut looked_at = 0;
        let filled = (|| {
            for (at, photo) in photos.iter().enumerate() {
                let stem = &photo[0].stem;
                if !stems.contains(stem) {
                    continue;
                }
                if cancel.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let (jpeg, unreadable) = picture_of(album_dir, &photos, &[at])?;
                not_filled.extend(unreadable);
                let facts = PhotoFacts {
                    album: album.unwrap_or_default().to_string(),
                    place: place_of(stem)?,
                    people: folder.people_of(stem)?,
                    caption: folder.annotations_of(stem)?.caption,
                };
                let wrote = match &jpeg {
                    Some(jpeg) => self
                        .describer
                        .page_of_photo(jpeg, &facts, &self.languages)?,
                    // Nothing to show a model: remembered, not to try again.
                    None => Ok(Default::default()),
                };
                match wrote {
                    Ok(wrote) => {
                        let unnamed = |name: &&String| !names_someone(name, &facts.people);
                        let wanted: Vec<String> =
                            wrote.categories.iter().filter(unnamed).cloned().collect();
                        let new: Vec<String> = wanted
                            .iter()
                            .filter(|name| !categories.contains_key(*name))
                            .cloned()
                            .collect();
                        if !new.is_empty() {
                            let Some(found) = lookup.categories(&new, cancel)? else {
                                return Ok(());
                            };
                            categories.extend(new.into_iter().zip(found));
                        }
                        let shown: Vec<String> =
                            wrote.subjects.iter().filter(unnamed).cloned().collect();
                        for name in &shown {
                            if !subjects.contains_key(name) {
                                let Some(found) = lookup.subject(name, self.told_in, cancel)?
                                else {
                                    return Ok(());
                                };
                                subjects.insert(name.clone(), found);
                            }
                        }
                        folder.set_commons_fields(
                            stem,
                            &Proposed {
                                model: self.describer.model().to_string(),
                                title: wrote.title,
                                texts: wrote.texts,
                                categories: known(&wanted, &categories),
                                subjects: known(&shown, &subjects),
                            },
                        )?;
                    }
                    Err(reason) => not_filled.push(NotDescribed {
                        name: stem.clone(),
                        reason,
                    }),
                }
                looked_at += 1;
                on_photo(looked_at, stems.len());
            }
            Ok(())
        })();
        // Also when it stopped on an error: the album says more than it did.
        if looked_at > 0 {
            folder.write_manifest_and_state()?;
        }
        filled.map(|()| not_filled)
    }
}

/// What was found of these names, each thing once.
fn known(names: &[String], found: &HashMap<String, Option<Found>>) -> Vec<Found> {
    let mut known: Vec<Found> = Vec::new();
    for one in names.iter().filter_map(|name| found.get(name)?.as_ref()) {
        if !known.iter().any(|other| other.id == one.id) {
            known.push(one.clone());
        }
    }
    known
}
