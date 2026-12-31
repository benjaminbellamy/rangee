//! Who took a photo and what others may do with it, written in the copies
//! that are shared, never in the photos of the drive.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::folder_db::{FileRecord, FolderDb, listed_exports};
use crate::metadata::read_author;
use crate::publish::{Files, files_to_send};
use crate::xmp::{DC, RDF, escaped, packet};
use crate::{Error, Result};

const XMP_RIGHTS: &str = "http://ns.adobe.com/xap/1.0/rights/";
const CC: &str = "http://creativecommons.org/ns#";
/// What begins the part of a JPEG that holds XMP.
const XMP_HEAD: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const EXIF_HEAD: &[u8] = b"Exif\0\0";
/// The most bytes a part of a JPEG holds, its length included.
const MOST_IN_PART: usize = u16::MAX as usize;

/// What others may do with a shared photo. Commons takes only some of them:
/// see [`crate::commons::Licence`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Licence {
    /// All rights reserved.
    Reserved,
    Zero,
    By,
    BySa,
    ByNc,
    ByNcSa,
    ByNd,
    ByNcNd,
}

impl Licence {
    pub const ALL: [Licence; 8] = [
        Licence::Reserved,
        Licence::Zero,
        Licence::By,
        Licence::BySa,
        Licence::ByNc,
        Licence::ByNcSa,
        Licence::ByNd,
        Licence::ByNcNd,
    ];

    /// The name it is kept under in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Licence::Reserved => "all-rights-reserved",
            Licence::Zero => "cc0-1.0",
            Licence::By => "cc-by-4.0",
            Licence::BySa => "cc-by-sa-4.0",
            Licence::ByNc => "cc-by-nc-4.0",
            Licence::ByNcSa => "cc-by-nc-sa-4.0",
            Licence::ByNd => "cc-by-nd-4.0",
            Licence::ByNcNd => "cc-by-nc-nd-4.0",
        }
    }

    pub fn parse(code: &str) -> Option<Licence> {
        Licence::ALL
            .into_iter()
            .find(|licence| licence.code() == code)
    }

    /// Its name, the same in every language, and the address of its text;
    /// `None` when all rights are reserved.
    pub fn name(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Licence::Reserved => return None,
            Licence::Zero => ("CC0", "https://creativecommons.org/publicdomain/zero/1.0/"),
            Licence::By => ("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/"),
            Licence::BySa => (
                "CC BY-SA 4.0",
                "https://creativecommons.org/licenses/by-sa/4.0/",
            ),
            Licence::ByNc => (
                "CC BY-NC 4.0",
                "https://creativecommons.org/licenses/by-nc/4.0/",
            ),
            Licence::ByNcSa => (
                "CC BY-NC-SA 4.0",
                "https://creativecommons.org/licenses/by-nc-sa/4.0/",
            ),
            Licence::ByNd => (
                "CC BY-ND 4.0",
                "https://creativecommons.org/licenses/by-nd/4.0/",
            ),
            Licence::ByNcNd => (
                "CC BY-NC-ND 4.0",
                "https://creativecommons.org/licenses/by-nc-nd/4.0/",
            ),
        })
    }

    /// Whether it says nothing without the name of the author.
    pub fn needs_author(self) -> bool {
        self != Licence::Zero
    }
}

/// The name a photo of an album holds of its author. The copy other software
/// exported of it may have lost it: its own files are then asked.
pub(crate) fn author_of(
    album_dir: &Path,
    photo: &[FileRecord],
    exports: &[String],
) -> Result<Option<String>> {
    for file in files_to_send(album_dir, photo, exports, Files::WithRaw)? {
        let author = read_author(&file.path).map_err(Error::io(&file.path))?;
        if author.is_some() {
            return Ok(author);
        }
    }
    Ok(None)
}

/// The name each of these photos holds of its author, in the same order. A
/// photo is given by the folder that holds it and its name.
pub fn authors_of(photos: &[(PathBuf, String)]) -> Result<Vec<Option<String>>> {
    let mut found = vec![None; photos.len()];
    let mut by_folder: BTreeMap<&Path, BTreeMap<&str, usize>> = BTreeMap::new();
    for (at, (folder, stem)) in photos.iter().enumerate() {
        by_folder.entry(folder).or_default().insert(stem, at);
    }
    for (folder, wanted) in by_folder {
        let exports = listed_exports(folder)?;
        for photo in FolderDb::open_read_only(folder)?.files_by_photo()? {
            if let Some(at) = wanted.get(photo[0].stem.as_str()) {
                found[*at] = author_of(folder, &photo, &exports)?;
            }
        }
    }
    Ok(found)
}

/// What a shared copy says of its author.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rights {
    /// The name for the photos that hold none.
    pub author: String,
    pub licence: Licence,
}

impl Rights {
    /// The same for several photos, each with the name it holds: all their
    /// authors, each once.
    pub fn naming<'a>(&'a self, found: impl IntoIterator<Item = Option<&'a str>>) -> Rights {
        let mut names: Vec<&str> = Vec::new();
        for name in found {
            let name = name.unwrap_or(self.author.trim());
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        Rights {
            author: names.join(", "),
            licence: self.licence,
        }
    }

    /// In one line that every language reads: "© Ada, CC BY 4.0".
    pub fn line(&self) -> String {
        let author = self.author.trim();
        match (self.licence, self.licence.name()) {
            (_, None) => format!("© {author}"),
            (_, Some((name, _))) if author.is_empty() => name.to_string(),
            // CC0 gives the copyright up.
            (Licence::Zero, Some((name, _))) => format!("{author}, {name}"),
            (_, Some((name, _))) => format!("© {author}, {name}"),
        }
    }

    fn description(&self) -> String {
        let author = escaped(self.author.trim());
        let address = self.licence.name().map(|(_, address)| address);
        let mut said = format!(
            "  <rdf:Description rdf:about=\"\"\n    \
             xmlns:rdf=\"{RDF}\"\n    \
             xmlns:dc=\"{DC}\"\n    \
             xmlns:xmpRights=\"{XMP_RIGHTS}\"\n    \
             xmlns:cc=\"{CC}\"\n   \
             xmpRights:Marked=\"{}\"",
            match self.licence {
                Licence::Zero => "False",
                _ => "True",
            }
        );
        if let Some(address) = address {
            said.push_str(&format!("\n   xmpRights:WebStatement=\"{address}\""));
        }
        said.push_str(">\n");
        if !author.is_empty() {
            said.push_str(&format!(
                "   <dc:creator><rdf:Seq><rdf:li>{author}</rdf:li></rdf:Seq></dc:creator>\n   \
                 <cc:attributionName>{author}</cc:attributionName>\n"
            ));
        }
        said.push_str(&format!(
            "   <dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:rights>\n",
            escaped(&self.line())
        ));
        if let Some(address) = address {
            said.push_str(&format!("   <cc:license rdf:resource=\"{address}\"/>\n"));
        }
        said.push_str("  </rdf:Description>\n ");
        said
    }

    /// The same JPEG, that also says this. What other software wrote in its
    /// XMP stays, unless it names an author or rights of its own. `None` when
    /// it is no JPEG.
    pub fn written_in(&self, jpeg: &[u8]) -> Option<Vec<u8>> {
        let rest = jpeg.strip_prefix(&[0xFF, 0xD8])?;
        // The parts before the picture: where the XMP is, or is to go.
        let (mut at, mut after_exif, mut held) = (0, 0, None);
        while let [0xFF, marker @ 0xE0..=0xEF, high, low, ..] = rest[at..] {
            let end = at + 2 + usize::from(u16::from_be_bytes([high, low]));
            let part = rest.get(at + 4..end)?;
            if marker == 0xE0 || part.starts_with(EXIF_HEAD) {
                after_exif = end;
            }
            if marker == 0xE1 && part.starts_with(XMP_HEAD) {
                held = Some((at, end, &part[XMP_HEAD.len()..]));
            }
            at = end;
        }
        let (from, to, before) = match held {
            Some((from, to, before)) => (from, to, std::str::from_utf8(before).ok()),
            None => (after_exif, after_exif, None),
        };
        let description = self.description();
        let with_others = before.and_then(|before| {
            const OWN: [&str; 4] = ["dc:creator", "dc:rights", "xmpRights:", "cc:license"];
            let end = before.rfind("</rdf:RDF>")?;
            let whole = format!("{}{description}{}", &before[..end], &before[end..]);
            let fits = whole.len() + XMP_HEAD.len() + 2 <= MOST_IN_PART;
            (fits && !OWN.iter().any(|name| before.contains(name))).then_some(whole)
        });
        let xmp = with_others.unwrap_or_else(|| packet(&description));
        let length = u16::try_from(xmp.len() + XMP_HEAD.len() + 2).ok()?;
        let mut written = vec![0xFF, 0xD8];
        written.extend(&rest[..from]);
        written.extend([0xFF, 0xE1]);
        written.extend(length.to_be_bytes());
        written.extend(XMP_HEAD);
        written.extend(xmp.as_bytes());
        written.extend(&rest[to..]);
        Some(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xmp::other_from_xmp;

    fn part(marker: u8, head: &[u8], said: &[u8]) -> Vec<u8> {
        let length = (head.len() + said.len() + 2) as u16;
        [&[0xFF, marker], &length.to_be_bytes()[..], head, said].concat()
    }

    fn jpeg(parts: &[Vec<u8>]) -> Vec<u8> {
        [
            &[0xFF, 0xD8][..],
            &parts.concat(),
            b"\xFF\xDBthe picture\xFF\xD9",
        ]
        .concat()
    }

    fn xmp_in(jpeg: &[u8]) -> String {
        let find = |mark: &[u8]| jpeg.windows(mark.len()).position(|part| part == mark);
        let start = find(XMP_HEAD).unwrap();
        let length = usize::from(u16::from_be_bytes([jpeg[start - 2], jpeg[start - 1]]));
        let xmp = &jpeg[start + XMP_HEAD.len()..start - 2 + length];
        String::from_utf8(xmp.to_vec()).unwrap()
    }

    fn ada(licence: Licence) -> Rights {
        Rights {
            author: " Ada & <Co> ".to_string(),
            licence,
        }
    }

    #[test]
    fn the_line_reads_in_every_language() {
        assert_eq!(ada(Licence::Reserved).line(), "© Ada & <Co>");
        assert_eq!(ada(Licence::ByNcSa).line(), "© Ada & <Co>, CC BY-NC-SA 4.0");
        assert_eq!(ada(Licence::Zero).line(), "Ada & <Co>, CC0");
        let nobody = Rights {
            author: String::new(),
            licence: Licence::Zero,
        };
        assert_eq!(nobody.line(), "CC0");
        for licence in Licence::ALL {
            assert_eq!(Licence::parse(licence.code()), Some(licence));
        }
    }

    #[test]
    fn all_the_authors_of_several_photos_are_named_once() {
        let named = |found: &[Option<&str>]| ada(Licence::By).naming(found.iter().copied()).line();
        assert_eq!(
            named(&[Some("Grace"), None, Some("Grace"), None]),
            "© Grace, Ada & <Co>, CC BY 4.0"
        );
        // The name typed is for the photos that hold none.
        assert_eq!(named(&[Some("Grace")]), "© Grace, CC BY 4.0");
    }

    #[test]
    fn a_copy_says_its_author_and_its_licence_and_keeps_its_picture() {
        let exif = part(0xE1, EXIF_HEAD, b"what the camera said");
        let colours = part(0xE2, b"ICC_PROFILE\0", b"colours");
        let plain = jpeg(&[exif.clone(), colours.clone()]);
        let written = ada(Licence::By).written_in(&plain).unwrap();
        // Between the two, and nothing else is touched.
        assert!(written.starts_with(&[&[0xFF, 0xD8][..], &exif].concat()));
        assert!(written.ends_with(&[&colours[..], b"\xFF\xDBthe picture\xFF\xD9"].concat()));
        let xmp = xmp_in(&written);
        let read = other_from_xmp(&xmp).unwrap();
        assert_eq!(read.creators, ["Ada & <Co>"]);
        assert_eq!(read.rights, "© Ada & <Co>, CC BY 4.0");
        assert!(
            xmp.contains(
                "cc:license rdf:resource=\"https://creativecommons.org/licenses/by/4.0/\""
            )
        );
        // Written twice, it is the same: Immich knows a file by its bytes.
        assert_eq!(ada(Licence::By).written_in(&written).unwrap(), written);
        assert_eq!(ada(Licence::By).written_in(b"a raw file"), None);
    }

    #[test]
    fn what_other_software_said_stays_but_another_author_does_not() {
        let said = |more: &str| {
            let said = packet(&format!(
                "<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
                 xmlns:dc=\"{DC}\" xmp:Rating=\"4\">{more}</rdf:Description>"
            ));
            jpeg(&[part(0xE1, XMP_HEAD, said.as_bytes())])
        };
        let read = |jpeg: &[u8]| {
            let written = ada(Licence::Reserved).written_in(jpeg).unwrap();
            other_from_xmp(&xmp_in(&written)).unwrap()
        };
        let kept = read(&said(""));
        assert_eq!((kept.annotations.stars, &*kept.rights), (4, "© Ada & <Co>"));
        let other = "<dc:creator><rdf:Seq><rdf:li>Bob</rdf:li></rdf:Seq></dc:creator>";
        assert_eq!(read(&said(other)).creators, ["Ada & <Co>"]);
    }
}
