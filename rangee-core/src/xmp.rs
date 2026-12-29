//! What is said of a photo beside it: its stars, colour label, keywords,
//! title and caption, kept in a standard XMP file named after the photo
//! (`DSCF1234.xmp`), which other software reads too.

use std::fs;
use std::io;
use std::path::Path;

use crate::folder_db::write_atomically;
use crate::keyword_tree::KeywordTree;
use crate::{Error, Result};

pub(crate) const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub(crate) const XMP: &str = "http://ns.adobe.com/xap/1.0/";
pub(crate) const DC: &str = "http://purl.org/dc/elements/1.1/";
const XML: &str = "http://www.w3.org/XML/1998/namespace";
const META: &str = "adobe:ns:meta/";
const DARKTABLE: &str = "http://darktable.sf.net/";
/// The IPTC extension, whose `PersonInImage` names the people a photo shows.
const IPTC_EXT: &str = "http://iptc.org/std/Iptc4xmpExt/2008-02-29/";
/// EXIF as XMP says it: the names of the later editions of EXIF, such as the
/// lens, have a namespace of their own.
const EXIF: &str = "http://ns.adobe.com/exif/1.0/";
const EXIF_EX: &str = "http://cipa.jp/exif/1.0/";
const LIGHTROOM: &str = "http://ns.adobe.com/lightroom/1.0/";
/// The start of the keywords darktable adds by itself to tell what it did
/// with a file, in the list that keeps keywords with their parents.
const DARKTABLE_OWN_KEYWORDS: &str = "darktable|";

pub const MOST_STARS: u8 = 5;

/// The colour labels other software knows, by the English names it writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Red,
    Yellow,
    Green,
    Blue,
    Purple,
}

impl Label {
    pub const ALL: [Label; 5] = [
        Label::Red,
        Label::Yellow,
        Label::Green,
        Label::Blue,
        Label::Purple,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Label::Red => "Red",
            Label::Yellow => "Yellow",
            Label::Green => "Green",
            Label::Blue => "Blue",
            Label::Purple => "Purple",
        }
    }

    /// The label a name stands for, whatever its case; `None` for a name
    /// that is not one of the five.
    pub fn parse(text: &str) -> Option<Label> {
        Label::ALL
            .into_iter()
            .find(|label| label.as_str().eq_ignore_ascii_case(text.trim()))
    }
}

/// The lens a photo was taken with, said beside the photo when the camera
/// wrote another one: it knows nothing of a lens without contacts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaidLens {
    /// Empty when the photo was taken without a lens, or with one that has no
    /// name: the camera is still wrong.
    pub name: String,
    /// In tenths of a millimetre; `None` when it is not known.
    pub focal_tenths: Option<u32>,
}

impl SaidLens {
    pub fn new(name: &str, focal_length: Option<f64>) -> SaidLens {
        SaidLens {
            name: name.to_string(),
            focal_tenths: focal_length.map(|focal| (focal * 10.0).round() as u32),
        }
    }

    /// Said of a photo no lens is to be named for.
    pub fn no_lens() -> SaidLens {
        SaidLens::default()
    }

    pub fn is_no_lens(&self) -> bool {
        self.name.is_empty()
    }

    /// In millimetres.
    pub fn focal_length(&self) -> Option<f64> {
        self.focal_tenths.map(|tenths| f64::from(tenths) / 10.0)
    }
}

/// The millimetres of a focal length as EXIF writes it, a fraction.
fn millimetres(text: &str) -> Option<f64> {
    let (part, whole) = text.split_once('/').unwrap_or((text, "1"));
    let (part, whole): (f64, f64) = (part.trim().parse().ok()?, whole.trim().parse().ok()?);
    (part > 0.0 && whole > 0.0).then(|| part / whole)
}

/// What is said of one photo. Empty texts and no stars mean nothing is said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Annotations {
    /// From 0, no star, to `MOST_STARS`.
    pub stars: u8,
    pub label: Option<Label>,
    /// In the order they were given, each once.
    pub keywords: Vec<String>,
    pub title: String,
    pub caption: String,
    /// The people the photo shows, each once. rangée writes there the
    /// names given to its faces, and nothing else.
    pub people: Vec<String>,
    /// `None` leaves what the photo file says.
    pub lens: Option<SaidLens>,
}

impl Annotations {
    pub fn is_empty(&self) -> bool {
        *self == Annotations::default()
    }
}

/// The name of the file that holds what is said of a photo.
pub fn sidecar_name(stem: &str) -> String {
    format!("{stem}.xmp")
}

/// What the file says of its photo; `None` when there is no such file.
pub fn read_sidecar(path: &Path) -> Result<Option<Annotations>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(path)(error)),
    };
    from_xmp(&text).map(Some).map_err(|reason| Error::Sidecar {
        path: path.to_path_buf(),
        reason,
    })
}

/// Makes the file say this of its photo. What other software wrote in it
/// about anything else is kept as it was; a file that holds nothing but
/// what rangée writes is deleted once there is nothing left to say. The
/// keywords sorted in the tree of the drive are also written with their
/// parents, for the software that shows them so.
pub fn write_sidecar(path: &Path, wanted: &Annotations) -> Result<()> {
    let existing = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(Error::io(path)(error)),
    };
    let refused = |reason| Error::Sidecar {
        path: path.to_path_buf(),
        reason,
    };
    let tree = KeywordTree::of_folder(path.parent().unwrap_or(path))?;
    let Some(existing) = existing else {
        if wanted.is_empty() {
            return Ok(());
        }
        return write_atomically(path, &own_xmp(wanted, &paths_of(wanted, &tree)));
    };
    if wanted.is_empty() && is_own(&existing).map_err(refused)? {
        return fs::remove_file(path).map_err(Error::io(path));
    }
    write_atomically(path, &revised(&existing, wanted, &tree).map_err(refused)?)
}

/// Whether an XMP text holds nothing but what rangée writes.
pub(crate) fn is_own(text: &str) -> std::result::Result<bool, String> {
    Ok(own_xmp(&from_xmp(text)?, &paths_in(text)?) == text)
}

/// The keywords of a photo with their parents, for those that are sorted.
fn paths_of(annotations: &Annotations, tree: &KeywordTree) -> Vec<String> {
    annotations
        .keywords
        .iter()
        .filter_map(|word| tree.path_of(word))
        .collect()
}

/// The keywords an XMP text gives with their parents.
fn paths_in(text: &str) -> std::result::Result<Vec<String>, String> {
    let document = roxmltree::Document::parse(text).map_err(|error| error.to_string())?;
    Ok(document
        .descendants()
        .filter(|node| node.has_tag_name((LIGHTROOM, "hierarchicalSubject")))
        .flat_map(items)
        .filter_map(|item| item.text())
        .map(|path| path.trim().to_string())
        .collect())
}

/// An XMP text made to say `wanted` of its photo, everything else in it
/// kept as it was: only the values that change are taken out, and the new
/// ones are added in a description of their own. Keywords other software
/// gave parents to are kept, but for those `tree` sorts.
pub fn revised(
    existing: &str,
    wanted: &Annotations,
    tree: &KeywordTree,
) -> std::result::Result<String, String> {
    let paths = paths_of(wanted, tree);
    if is_own(existing)? {
        return Ok(own_xmp(wanted, &paths));
    }
    let said = from_xmp(existing)?;
    let document = roxmltree::Document::parse(existing).map_err(|error| error.to_string())?;
    // What changes, as the properties that hold it, and what is to be said
    // instead: only that, so that nothing else is written twice.
    let mut gone: Vec<(&str, &str)> = Vec::new();
    let mut added = Annotations::default();
    if wanted.stars != said.stars {
        gone.push((XMP, "Rating"));
        added.stars = wanted.stars;
    }
    if wanted.label != said.label {
        gone.push((XMP, "Label"));
        added.label = wanted.label;
    }
    if wanted.keywords != said.keywords {
        gone.push((DC, "subject"));
        added.keywords = wanted.keywords.clone();
    }
    if wanted.title != said.title {
        gone.push((DC, "title"));
        added.title = wanted.title.clone();
    }
    if wanted.caption != said.caption {
        gone.push((DC, "description"));
        added.caption = wanted.caption.clone();
    }
    if wanted.people != said.people {
        gone.push((IPTC_EXT, "PersonInImage"));
        added.people = wanted.people.clone();
    }
    if wanted.lens != said.lens {
        gone.push((EXIF_EX, "LensModel"));
        gone.push((EXIF, "FocalLength"));
        added.lens = wanted.lens.clone();
    }
    let paths_before = paths_in(existing)?;
    let mut paths_after: Vec<String> = paths_before
        .iter()
        .filter(|path| !tree.is_ours(path))
        .cloned()
        .collect();
    paths_after.extend(paths);
    let paths_change = paths_after != paths_before;
    if paths_change {
        gone.push((LIGHTROOM, "hierarchicalSubject"));
    } else {
        paths_after.clear();
    }
    if gone.is_empty() {
        return Ok(existing.to_string());
    }

    // The pieces of the text to take out, then the place of the addition.
    let mut cuts: Vec<std::ops::Range<usize>> = Vec::new();
    for description in document
        .descendants()
        .filter(|node| node.has_tag_name((RDF, "Description")))
    {
        for &(namespace, name) in &gone {
            cuts.extend(
                description
                    .attributes()
                    .filter(|attribute| {
                        attribute.namespace() == Some(namespace) && attribute.name() == name
                    })
                    .map(|attribute| attribute.range()),
            );
            cuts.extend(
                description
                    .children()
                    .filter(|child| child.has_tag_name((namespace, name)))
                    .map(|child| child.range()),
            );
        }
    }
    let whole = document
        .descendants()
        .find(|node| node.has_tag_name((RDF, "RDF")))
        .ok_or("it has no rdf:RDF element")?
        .range();
    let closing = existing[whole.clone()]
        .rfind("</")
        .map(|at| whole.start + at)
        .ok_or("its rdf:RDF element holds nothing")?;

    let mut text = existing.to_string();
    if !added.is_empty() || !paths_after.is_empty() {
        text.insert_str(closing, &description_of(&added, &paths_after));
    }
    // From the end, so that what is cut does not move what is still to cut.
    cuts.sort_by_key(|cut| std::cmp::Reverse(cut.start));
    for cut in cuts {
        text.replace_range(cut, "");
    }
    // Nothing is written that would not be read back as what was asked.
    let reads = from_xmp(&text)?;
    if reads != *wanted {
        return Err(format!(
            "it cannot be made to say {wanted:?}: it would say {reads:?}"
        ));
    }
    Ok(text)
}

/// What an XMP text says of its photo. What it says of anything else is
/// left out, and so are a rating out of the scale (brought back into it) and
/// a label that is not one of the five.
pub fn from_xmp(text: &str) -> std::result::Result<Annotations, String> {
    let document = roxmltree::Document::parse(text).map_err(|error| error.to_string())?;
    let mut found = Annotations::default();
    let descriptions = document
        .descendants()
        .filter(|node| node.has_tag_name((RDF, "Description")));
    for description in descriptions {
        // A simple value is written either as an attribute or as an element.
        let simple = |namespace: &str, name: &str| -> Option<String> {
            description
                .attribute((namespace, name))
                .or_else(|| child(description, namespace, name)?.text())
                .map(|value| value.trim().to_string())
        };
        if let Some(name) = simple(EXIF_EX, "LensModel") {
            let focal = simple(EXIF, "FocalLength").and_then(|focal| millimetres(&focal));
            found.lens = Some(SaidLens::new(&name, focal));
        }
        if let Some(rating) = simple(XMP, "Rating") {
            let rating: f64 = rating
                .parse()
                .map_err(|_| format!("rating {rating:?} is not a number"))?;
            // Below zero is how some software says "rejected".
            found.stars = rating.clamp(0.0, f64::from(MOST_STARS)).round() as u8;
        }
        if let Some(label) = simple(XMP, "Label") {
            found.label = Label::parse(&label);
        }
        if let Some(subject) = child(description, DC, "subject") {
            for word in items(subject) {
                let word = word.text().unwrap_or_default().trim().to_string();
                if !word.is_empty() && !found.keywords.contains(&word) {
                    found.keywords.push(word);
                }
            }
        }
        if let Some(people) = child(description, IPTC_EXT, "PersonInImage") {
            for person in items(people) {
                let person = person.text().unwrap_or_default().trim().to_string();
                if !person.is_empty() && !found.people.contains(&person) {
                    found.people.push(person);
                }
            }
        }
        for (name, into) in [
            ("title", &mut found.title),
            ("description", &mut found.caption),
        ] {
            let Some(texts) = child(description, DC, name) else {
                continue;
            };
            // One text per language: the one for any language when there
            // is one, else the first.
            let texts: Vec<_> = items(texts).collect();
            let chosen = texts
                .iter()
                .find(|text| text.attribute((XML, "lang")) == Some("x-default"))
                .or(texts.first());
            if let Some(chosen) = chosen {
                *into = chosen.text().unwrap_or_default().trim().to_string();
            }
        }
    }
    Ok(found)
}

/// What the XMP file other software keeps for a file says, as far as
/// rangée understands it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OtherSidecar {
    /// What wrote the file, when it tells.
    pub software: String,
    /// Keywords are given with their parents (`places|France|Paris`) when
    /// the file keeps them so, and without those darktable adds by itself.
    pub annotations: Annotations,
    pub creators: Vec<String>,
    pub rights: String,
    /// The names darktable gives the edit steps it recorded as turned on,
    /// each once, in the order of the file.
    pub edit_steps: Vec<String>,
}

impl OtherSidecar {
    /// Its keywords without their parents (`Paris` for `places|France|Paris`),
    /// each once whatever its case: rangée keeps keywords as a flat list.
    pub fn flat_keywords(&self) -> Vec<String> {
        let mut flat: Vec<String> = Vec::new();
        for word in &self.annotations.keywords {
            let leaf = word.rsplit('|').next().unwrap_or(word).trim();
            if !leaf.is_empty() && !flat.iter().any(|known| known.eq_ignore_ascii_case(leaf)) {
                flat.push(leaf.to_string());
            }
        }
        flat
    }
}

/// Reads the XMP file other software keeps for a file.
pub fn read_other_sidecar(path: &Path) -> Result<OtherSidecar> {
    let text = fs::read_to_string(path).map_err(Error::io(path))?;
    other_from_xmp(&text).map_err(|reason| Error::Sidecar {
        path: path.to_path_buf(),
        reason,
    })
}

pub(crate) fn other_from_xmp(text: &str) -> std::result::Result<OtherSidecar, String> {
    let mut found = OtherSidecar {
        annotations: from_xmp(text)?,
        ..OtherSidecar::default()
    };
    let document = roxmltree::Document::parse(text).map_err(|error| error.to_string())?;
    let texts_of = |node: roxmltree::Node| -> Vec<String> {
        items(node)
            .map(|item| item.text().unwrap_or_default().trim().to_string())
            .filter(|text| !text.is_empty())
            .collect()
    };
    let mut with_parents = None;
    for description in document
        .descendants()
        .filter(|node| node.has_tag_name((RDF, "Description")))
    {
        if description.attribute((DARKTABLE, "xmp_version")).is_some() {
            found.software = "darktable".to_string();
        }
        if let Some(creators) = child(description, DC, "creator") {
            found.creators = texts_of(creators);
        }
        if let Some(rights) = child(description, DC, "rights") {
            found.rights = texts_of(rights).into_iter().next().unwrap_or_default();
        }
        if let Some(subjects) = child(description, LIGHTROOM, "hierarchicalSubject") {
            with_parents = Some(texts_of(subjects));
        }
        if let Some(history) = child(description, DARKTABLE, "history") {
            for step in items(history) {
                let name = step.attribute((DARKTABLE, "operation")).unwrap_or_default();
                if step.attribute((DARKTABLE, "enabled")) == Some("1")
                    && !name.is_empty()
                    && !found.edit_steps.iter().any(|known| known == name)
                {
                    found.edit_steps.push(name.to_string());
                }
            }
        }
    }
    if let Some(mut keywords) = with_parents {
        keywords.retain(|word| !word.starts_with(DARKTABLE_OWN_KEYWORDS));
        found.annotations.keywords = keywords;
    }
    if found.software.is_empty() {
        found.software = document
            .descendants()
            .find(|node| node.has_tag_name((META, "xmpmeta")))
            .and_then(|meta| meta.attribute((META, "xmptk")))
            .unwrap_or_default()
            .to_string();
    }
    Ok(found)
}

fn child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    namespace: &str,
    name: &str,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.children()
        .find(|child| child.has_tag_name((namespace, name)))
}

/// The items of the list a property holds.
fn items<'a, 'input>(
    property: roxmltree::Node<'a, 'input>,
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> {
    property
        .descendants()
        .filter(|node| node.has_tag_name((RDF, "li")))
}

/// The description that says this of a photo, to put in an XMP text: what
/// is empty is left out. `paths` are its keywords with their parents.
fn description_of(annotations: &Annotations, paths: &[String]) -> String {
    let mut simple = String::new();
    if annotations.stars > 0 {
        simple.push_str(&format!(" xmp:Rating=\"{}\"", annotations.stars));
    }
    if let Some(label) = annotations.label {
        simple.push_str(&format!(" xmp:Label=\"{}\"", label.as_str()));
    }
    // Its namespaces are told only when they are used, as those below.
    let mut exif = String::new();
    if let Some(lens) = &annotations.lens {
        exif = format!("xmlns:exif=\"{EXIF}\"\n    xmlns:exifEX=\"{EXIF_EX}\"\n   ");
        simple.push_str(&format!(" exifEX:LensModel=\"{}\"", escaped(&lens.name)));
        if let Some(tenths) = lens.focal_tenths {
            simple.push_str(&format!(" exif:FocalLength=\"{tenths}/10\""));
        }
    }
    let mut lists = String::new();
    if !annotations.keywords.is_empty() {
        lists.push_str("   <dc:subject>\n    <rdf:Bag>\n");
        for word in &annotations.keywords {
            lists.push_str(&format!("     <rdf:li>{}</rdf:li>\n", escaped(word)));
        }
        lists.push_str("    </rdf:Bag>\n   </dc:subject>\n");
    }
    // Its namespace is told only when it is used, as the one of people.
    let mut lightroom = String::new();
    if !paths.is_empty() {
        lightroom = format!("xmlns:lr=\"{LIGHTROOM}\"\n   ");
        lists.push_str("   <lr:hierarchicalSubject>\n    <rdf:Bag>\n");
        for path in paths {
            lists.push_str(&format!("     <rdf:li>{}</rdf:li>\n", escaped(path)));
        }
        lists.push_str("    </rdf:Bag>\n   </lr:hierarchicalSubject>\n");
    }
    for (name, text) in [
        ("title", &annotations.title),
        ("description", &annotations.caption),
    ] {
        if !text.is_empty() {
            lists.push_str(&format!(
                "   <dc:{name}>\n    <rdf:Alt>\n     <rdf:li xml:lang=\"x-default\">{}</rdf:li>\n    </rdf:Alt>\n   </dc:{name}>\n",
                escaped(text)
            ));
        }
    }
    // Its namespace is told only when it is used: a file that names
    // nobody is written as it always was.
    let mut iptc = String::new();
    if !annotations.people.is_empty() {
        iptc = format!("xmlns:Iptc4xmpExt=\"{IPTC_EXT}\"\n   ");
        lists.push_str("   <Iptc4xmpExt:PersonInImage>\n    <rdf:Bag>\n");
        for person in &annotations.people {
            lists.push_str(&format!("     <rdf:li>{}</rdf:li>\n", escaped(person)));
        }
        lists.push_str("    </rdf:Bag>\n   </Iptc4xmpExt:PersonInImage>\n");
    }
    format!(
        "  <rdf:Description rdf:about=\"\"\n    \
         xmlns:rdf=\"{RDF}\"\n    \
         xmlns:xmp=\"{XMP}\"\n    \
         xmlns:dc=\"{DC}\"\n   {lightroom}{iptc}{exif}{simple}>\n\
         {lists}  \
         </rdf:Description>\n "
    )
}

/// The XMP text that says this of a photo, and nothing else.
pub fn to_xmp(annotations: &Annotations) -> String {
    own_xmp(annotations, &[])
}

/// The same with the keywords that have parents given with them.
fn own_xmp(annotations: &Annotations, paths: &[String]) -> String {
    packet(&description_of(annotations, paths))
}

/// An XMP text that holds one description.
pub(crate) fn packet(description: &str) -> String {
    // The first line and the last are what marks an XMP packet; the
    // character after `begin` is the byte order mark the standard asks for.
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"{RDF}\">\n\
         {description}\
         </rdf:RDF>\n\
         </x:xmpmeta>\n\
         <?xpacket end=\"w\"?>\n"
    )
}

pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyword_tree::Branch;

    /// On a drive where no keyword was sorted.
    fn revised(existing: &str, wanted: &Annotations) -> std::result::Result<String, String> {
        super::revised(existing, wanted, &KeywordTree::default())
    }

    fn with_keywords(words: &[&str]) -> Annotations {
        Annotations {
            keywords: words.iter().map(|word| word.to_string()).collect(),
            ..Annotations::default()
        }
    }

    #[test]
    fn the_lens_said_of_a_photo_is_written_as_exif_names_it() {
        let nikon = Annotations {
            stars: 4,
            lens: Some(SaidLens::new("Nikon \"105\" & 2.5", Some(105.0))),
            ..Annotations::default()
        };
        let text = to_xmp(&nikon);
        assert!(text.contains("exif:FocalLength=\"1050/10\""), "{text}");
        assert_eq!(from_xmp(&text).unwrap(), nikon);
        assert!(!to_xmp(&with_keywords(&["gym"])).contains("exif"));

        // Beside what other software wrote, which stays.
        let theirs = text.replace(
            "<rdf:Description",
            "<rdf:Description tiff:Make=\"Fuji\" xmlns:tiff=\"http://ns.adobe.com/tiff/1.0/\"",
        );
        let samyang = Annotations {
            lens: Some(SaidLens::new("Samyang 12mm", Some(12.0))),
            ..nikon.clone()
        };
        let changed = revised(&theirs, &samyang).unwrap();
        assert!(
            changed.contains("tiff:Make") && !changed.contains("1050/10"),
            "{changed}"
        );
        assert_eq!(from_xmp(&changed).unwrap(), samyang);
        let none = Annotations {
            lens: None,
            ..nikon
        };
        assert_eq!(from_xmp(&revised(&changed, &none).unwrap()).unwrap(), none);
    }

    #[test]
    fn a_photo_can_be_said_to_have_no_lens() {
        let said = Annotations {
            lens: Some(SaidLens::no_lens()),
            ..Annotations::default()
        };
        let text = to_xmp(&said);
        assert!(!text.contains("FocalLength"), "{text}");
        assert_eq!(from_xmp(&text).unwrap(), said);
        // Which is not the same as saying nothing.
        let nothing = revised(&text, &Annotations::default()).unwrap();
        assert_eq!(from_xmp(&nothing).unwrap(), Annotations::default());
    }

    #[test]
    fn sorted_keywords_are_also_written_with_their_parents() {
        let drive = tempfile::tempdir().unwrap();
        let album = drive.path().join("2026/2026-08 Tour");
        fs::create_dir_all(&album).unwrap();
        fs::create_dir(drive.path().join(".rangee")).unwrap();
        let sidecar = album.join("DSCF0001.xmp");
        let said = with_keywords(&["chair", "unknown", "Red & blue"]);
        let place = |word: &'static str, branch, group: &'static str| {
            crate::keyword_tree::change(drive.path(), move |tree| {
                tree.put(word, branch, group, true)
            })
            .unwrap();
        };
        let paths = || paths_in(&fs::read_to_string(&sidecar).unwrap()).unwrap();

        place("chair", Branch::Object, "Furniture");
        place("red & blue", Branch::Look, "");
        write_sidecar(&sidecar, &said).unwrap();
        assert_eq!(paths(), ["Object|Furniture|chair", "Look|Other|Red & blue"]);
        // The plain ones are all there, and are what is read.
        assert_eq!(read_sidecar(&sidecar).unwrap(), Some(said.clone()));

        // Moved in the tree, then the photo loses it.
        place("chair", Branch::Setting, "");
        write_sidecar(&sidecar, &said).unwrap();
        assert_eq!(
            paths(),
            ["Setting|Kind of place|chair", "Look|Other|Red & blue"]
        );
        write_sidecar(&sidecar, &with_keywords(&["unknown"])).unwrap();
        assert!(paths().is_empty());
        // Nothing left to say: the file is still known as rangée's own.
        write_sidecar(&sidecar, &said).unwrap();
        write_sidecar(&sidecar, &Annotations::default()).unwrap();
        assert!(!sidecar.exists());
    }

    #[test]
    fn the_parents_other_software_gave_are_kept() {
        let theirs = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
 <rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:lr="http://ns.adobe.com/lightroom/1.0/" xmlns:x1="urn:x" x1:kept="yes">
  <dc:subject><rdf:Bag><rdf:li>Paris</rdf:li><rdf:li>chair</rdf:li></rdf:Bag></dc:subject>
  <lr:hierarchicalSubject><rdf:Bag><rdf:li>places|France|Paris</rdf:li><rdf:li>Object|chair</rdf:li></rdf:Bag></lr:hierarchicalSubject>
 </rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let mut tree = KeywordTree::default();
        tree.put("chair", Branch::Object, "Furniture", true);
        let said = from_xmp(theirs).unwrap();

        let text = super::revised(theirs, &said, &tree).unwrap();

        assert_eq!(
            paths_in(&text).unwrap(),
            ["places|France|Paris", "Object|Furniture|chair"]
        );
        assert_eq!(from_xmp(&text).unwrap(), said);
        assert!(text.contains(r#"x1:kept="yes""#));
        // Said again, nothing changes.
        assert_eq!(super::revised(&text, &said, &tree).unwrap(), text);
    }

    fn said() -> Annotations {
        Annotations {
            stars: 4,
            label: Some(Label::Green),
            keywords: vec!["concert".to_string(), "Paris & <banlieue>".to_string()],
            people: vec!["Sarah B.".to_string(), "Lou".to_string()],
            title: "Sur \"scène\"".to_string(),
            caption: "Deux lignes\nd'un texte".to_string(),
            lens: Some(SaidLens::new("Nikon 105-2.5", Some(105.0))),
        }
    }

    #[test]
    fn what_is_written_is_read_back_the_same() {
        assert_eq!(from_xmp(&to_xmp(&said())).unwrap(), said());
        let nothing = Annotations::default();
        assert_eq!(from_xmp(&to_xmp(&nothing)).unwrap(), nothing);
        assert!(nothing.is_empty());
        assert!(!said().is_empty());
    }

    #[test]
    fn a_file_is_written_and_read_and_a_missing_one_says_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(sidecar_name("DSCF1234"));
        assert_eq!(path.file_name().unwrap(), "DSCF1234.xmp");
        assert_eq!(read_sidecar(&path).unwrap(), None);

        write_sidecar(&path, &said()).unwrap();

        assert_eq!(read_sidecar(&path).unwrap(), Some(said()));
        // Nothing else is left beside it.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// As other software writes it: values rangée knows, in both forms,
    /// among things it does not.
    const THEIRS: &str = r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Other 1.0">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
   xmp:Rating="3" xmp:Label="Rouge" crs:Exposure2012="+0.35">
   <dc:subject><rdf:Bag><rdf:li>theirs</rdf:li></rdf:Bag></dc:subject>
   <dc:title><rdf:Alt><rdf:li xml:lang="fr">Titre</rdf:li><rdf:li xml:lang="x-default">Title</rdf:li></rdf:Alt></dc:title>
   <crs:ToneCurve><rdf:Seq><rdf:li>0, 0</rdf:li><rdf:li>255, 255</rdf:li></rdf:Seq></crs:ToneCurve>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>
"#;

    #[test]
    fn what_other_software_wrote_is_kept_when_a_value_changes() {
        let said = from_xmp(THEIRS).unwrap();
        assert_eq!((said.stars, said.title.as_str()), (3, "Title"));

        // Nothing to change: not a byte moves.
        assert_eq!(revised(THEIRS, &said).unwrap(), THEIRS);

        let wanted = Annotations {
            stars: 5,
            caption: "A new caption".to_string(),
            ..said.clone()
        };
        let text = revised(THEIRS, &wanted).unwrap();

        assert_eq!(from_xmp(&text).unwrap(), wanted);
        // What was not changed is as it was, the title in French and the
        // label rangée does not know included.
        for kept in [
            r#"crs:Exposure2012="+0.35""#,
            r#"xmp:Label="Rouge""#,
            r#"<rdf:li xml:lang="fr">Titre</rdf:li>"#,
            "<crs:ToneCurve><rdf:Seq><rdf:li>0, 0</rdf:li><rdf:li>255, 255</rdf:li></rdf:Seq></crs:ToneCurve>",
            r#"x:xmptk="Other 1.0""#,
            "<?xpacket end=\"w\"?>",
        ] {
            assert!(text.contains(kept), "{kept} is gone from:\n{text}");
        }
        assert!(!text.contains(r#"xmp:Rating="3""#));
    }

    #[test]
    fn people_are_named_in_a_file_of_other_software_and_taken_out_again() {
        let said = from_xmp(THEIRS).unwrap();
        let wanted = Annotations {
            people: vec!["Lou".to_string()],
            ..said.clone()
        };
        let text = revised(THEIRS, &wanted).unwrap();
        assert!(text.contains("<Iptc4xmpExt:PersonInImage>"));
        assert!(text.contains(r#"crs:Exposure2012="+0.35""#));
        assert_eq!(from_xmp(&text).unwrap(), wanted);
        assert_eq!(from_xmp(&revised(&text, &said).unwrap()).unwrap(), said);
        // A file that names nobody is written as before there were names.
        assert!(!to_xmp(&said).contains("Iptc4xmpExt"));
    }

    #[test]
    fn a_file_of_other_software_is_kept_when_nothing_is_left_to_say() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("DSCF1.xmp");
        fs::write(&path, THEIRS).unwrap();

        write_sidecar(&path, &Annotations::default()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(from_xmp(&text).unwrap(), Annotations::default());
        assert!(text.contains(r#"crs:Exposure2012="+0.35""#));
        assert!(text.contains("<crs:ToneCurve>"));

        // One of rangée's own is deleted, and none is made to say nothing.
        let own = dir.path().join("DSCF2.xmp");
        write_sidecar(&own, &said()).unwrap();
        write_sidecar(&own, &Annotations::default()).unwrap();
        assert!(!own.exists());
        write_sidecar(&own, &Annotations::default()).unwrap();
        assert!(!own.exists());
    }

    #[test]
    fn values_written_as_elements_by_other_software_are_read() {
        let text = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/">
   <xmp:Rating>3</xmp:Rating>
   <xmp:Label>blue</xmp:Label>
  </rdf:Description>
  <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
   <dc:subject><rdf:Seq><rdf:li>one</rdf:li><rdf:li> two </rdf:li><rdf:li>one</rdf:li></rdf:Seq></dc:subject>
   <dc:title><rdf:Alt><rdf:li xml:lang="fr">Titre</rdf:li><rdf:li xml:lang="x-default">Title</rdf:li></rdf:Alt></dc:title>
   <dc:description><rdf:Alt><rdf:li xml:lang="fr">Seul texte</rdf:li></rdf:Alt></dc:description>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>"#;
        assert_eq!(
            from_xmp(text).unwrap(),
            Annotations {
                stars: 3,
                label: Some(Label::Blue),
                keywords: vec!["one".to_string(), "two".to_string()],
                title: "Title".to_string(),
                caption: "Seul texte".to_string(),
                people: Vec::new(),
                lens: None,
            }
        );
    }

    fn rated(rating: &str, label: &str) -> String {
        format!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="{RDF}">
<rdf:Description xmlns:xmp="{XMP}" xmp:Rating="{rating}" xmp:Label="{label}"/>
</rdf:RDF></x:xmpmeta>"#
        )
    }

    #[test]
    fn a_rating_out_of_the_scale_is_brought_back_into_it() {
        assert_eq!(from_xmp(&rated("-1", "Red")).unwrap().stars, 0);
        assert_eq!(from_xmp(&rated("9", "Red")).unwrap().stars, 5);
        assert_eq!(from_xmp(&rated("4.0", "Red")).unwrap().stars, 4);
    }

    #[test]
    fn a_label_that_is_not_one_of_the_five_is_no_label() {
        assert_eq!(from_xmp(&rated("1", "Rouge")).unwrap().label, None);
        assert_eq!(
            from_xmp(&rated("1", "PURPLE")).unwrap().label,
            Some(Label::Purple)
        );
    }

    #[test]
    fn a_file_of_darktable_tells_its_stars_keywords_author_and_edit_steps() {
        // The shape of a file darktable wrote on 2026-12-20, cut short.
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 4.4.0-Exiv2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:darktable="http://darktable.sf.net/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
   xmp:Rating="5"
   darktable:xmp_version="5">
   <darktable:history>
    <rdf:Seq>
     <rdf:li darktable:num="0" darktable:operation="exposure" darktable:enabled="1"/>
     <rdf:li darktable:num="1" darktable:operation="bloom" darktable:enabled="0"/>
     <rdf:li darktable:num="2" darktable:operation="filmicrgb" darktable:enabled="1"/>
     <rdf:li darktable:num="3" darktable:operation="exposure" darktable:enabled="1"/>
    </rdf:Seq>
   </darktable:history>
   <dc:creator><rdf:Seq><rdf:li>Someone</rdf:li></rdf:Seq></dc:creator>
   <dc:rights><rdf:Alt><rdf:li xml:lang="x-default">CC BY-SA 4.0</rdf:li></rdf:Alt></dc:rights>
   <dc:subject><rdf:Bag>
     <rdf:li>Paris</rdf:li><rdf:li>changed</rdf:li><rdf:li>darktable</rdf:li>
   </rdf:Bag></dc:subject>
   <lr:hierarchicalSubject><rdf:Bag>
     <rdf:li>places|Paris</rdf:li><rdf:li>darktable|changed</rdf:li>
   </rdf:Bag></lr:hierarchicalSubject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>"#;
        let found = other_from_xmp(text).unwrap();
        assert_eq!(found.software, "darktable");
        assert_eq!(found.annotations.stars, 5);
        assert_eq!(found.annotations.keywords, ["places|Paris"]);
        assert_eq!(found.flat_keywords(), ["Paris"]);
        assert_eq!(found.creators, ["Someone"]);
        assert_eq!(found.rights, "CC BY-SA 4.0");
        assert_eq!(found.edit_steps, ["exposure", "filmicrgb"]);
    }

    #[test]
    fn a_file_of_unknown_software_tells_what_wrote_it_and_its_plain_keywords() {
        let text = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Some Tool 1.2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
   <dc:subject><rdf:Bag><rdf:li>Paris</rdf:li></rdf:Bag></dc:subject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>"#;
        let found = other_from_xmp(text).unwrap();
        assert_eq!(found.software, "Some Tool 1.2");
        assert_eq!(found.annotations.keywords, ["Paris"]);
        assert!(found.edit_steps.is_empty());
    }

    #[test]
    fn a_text_that_is_not_xmp_is_refused_with_the_reason() {
        assert!(from_xmp("not xml at all <").is_err());
        assert!(
            from_xmp(&rated("many", "Red"))
                .unwrap_err()
                .contains("many")
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("DSCF1.xmp");
        fs::write(&path, "<broken").unwrap();
        let error = read_sidecar(&path).unwrap_err().to_string();
        assert!(error.contains("DSCF1.xmp"), "{error}");
    }
}
