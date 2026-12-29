//! Which photos of a page are shown: those of a rating, of a colour label,
//! of a camera, of a lens, of a keyword or of a person. Nothing is changed
//! of the others.

use std::collections::BTreeSet;

use crate::xmp::{Annotations, Label};

/// A rating, the one the user gave or rangée's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rated {
    Not,
    AtLeast(u8),
}

impl Rated {
    fn is(self, stars: u8) -> bool {
        match self {
            Rated::Not => stars == 0,
            Rated::AtLeast(least) => stars >= least,
        }
    }
}

/// What is known of a photo that a filter may ask for.
#[derive(Debug, Clone, Copy)]
pub struct Told<'a> {
    pub said: &'a Annotations,
    /// The stars rangée gives it; 0 for one it has not measured.
    pub own_stars: u8,
    pub camera: Option<&'a str>,
    pub lens: Option<&'a str>,
    /// Whether it probably names the wrong lens.
    pub lens_doubted: bool,
    pub people: &'a [String],
}

/// What a photo must match, every kind of thing asked for. Of several
/// labels, cameras, lenses, keywords or people, one is enough; none asked
/// for is no condition.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub rated: Option<Rated>,
    pub rated_by_rangee: Option<Rated>,
    /// `None` is a photo without a label.
    pub labels: Vec<Option<Label>>,
    /// The makers and models; `None` is a photo that does not say.
    pub cameras: Vec<Option<String>>,
    /// `None` is a photo that does not say.
    pub lenses: Vec<Option<String>>,
    /// Only the photos that probably name the wrong lens.
    pub lens_doubted: bool,
    /// As [`one_case`] writes them.
    pub keywords: BTreeSet<String>,
    pub people: BTreeSet<String>,
}

impl Filter {
    /// Whether every photo is kept.
    pub fn is_empty(&self) -> bool {
        *self == Filter::default()
    }

    pub fn keeps(&self, photo: &Told) -> bool {
        let one_of = |wanted: &[Option<String>], thing: Option<&str>| {
            wanted.is_empty() || wanted.iter().any(|wanted| wanted.as_deref() == thing)
        };
        self.rated.is_none_or(|rated| rated.is(photo.said.stars))
            && self
                .rated_by_rangee
                .is_none_or(|rated| rated.is(photo.own_stars))
            && (self.labels.is_empty() || self.labels.contains(&photo.said.label))
            && one_of(&self.cameras, photo.camera)
            && one_of(&self.lenses, photo.lens)
            && (!self.lens_doubted || photo.lens_doubted)
            && (self.keywords.is_empty()
                || photo
                    .said
                    .keywords
                    .iter()
                    .any(|word| self.keywords.contains(&one_case(word))))
            && (self.people.is_empty()
                || self.people.iter().any(|name| photo.people.contains(name)))
    }
}

/// A keyword as filters compare it: it is one whatever its case.
pub fn one_case(word: &str) -> String {
    word.to_lowercase()
}

/// Asks for a thing of a list, or no longer when it was asked for.
pub fn toggle<T: PartialEq>(wanted: &mut Vec<T>, thing: T) {
    match wanted.iter().position(|known| *known == thing) {
        Some(index) => {
            wanted.remove(index);
        }
        None => wanted.push(thing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(stars: u8, label: Option<Label>) -> Annotations {
        Annotations {
            stars,
            label,
            ..Annotations::default()
        }
    }

    fn told(said: &Annotations) -> Told<'_> {
        Told {
            said,
            own_stars: 0,
            camera: None,
            lens: None,
            lens_doubted: false,
            people: &[],
        }
    }

    #[test]
    fn a_filter_that_asks_for_nothing_keeps_all() {
        let filter = Filter::default();
        assert!(filter.is_empty());
        assert!(filter.keeps(&told(&said(0, None))));
    }

    #[test]
    fn photos_that_name_the_wrong_lens_can_be_asked_for() {
        let nothing = said(0, None);
        let doubted = Told {
            lens_doubted: true,
            ..told(&nothing)
        };
        let filter = Filter {
            lens_doubted: true,
            ..Filter::default()
        };
        assert!(!filter.is_empty());
        assert!(filter.keeps(&doubted));
        assert!(!filter.keeps(&told(&nothing)));
        assert!(Filter::default().keeps(&doubted));
    }

    #[test]
    fn a_rating_is_so_many_or_more_or_none() {
        let mut filter = Filter {
            rated: Some(Rated::AtLeast(3)),
            ..Filter::default()
        };
        let kept =
            |filter: &Filter| [0, 2, 3, 5].map(|stars| filter.keeps(&told(&said(stars, None))));
        assert_eq!(kept(&filter), [false, false, true, true]);
        filter.rated = Some(Rated::Not);
        assert_eq!(kept(&filter), [true, false, false, false]);
    }

    #[test]
    fn one_of_several_labels_cameras_or_people_is_enough() {
        let labels = Filter {
            labels: vec![Some(Label::Red), None],
            ..Filter::default()
        };
        assert!(labels.keeps(&told(&said(0, Some(Label::Red)))));
        assert!(labels.keeps(&told(&said(0, None))));
        assert!(!labels.keeps(&told(&said(0, Some(Label::Blue)))));

        let nothing = said(0, None);
        let taken = |camera, lens| Told {
            camera,
            lens,
            ..told(&nothing)
        };
        let cameras = Filter {
            cameras: vec![Some("FUJIFILM X-T3".to_string()), None],
            ..Filter::default()
        };
        assert!(cameras.keeps(&taken(Some("FUJIFILM X-T3"), None)));
        assert!(cameras.keeps(&taken(None, None)));
        assert!(!cameras.keeps(&taken(Some("FUJIFILM X-T30"), None)));
        let lenses = Filter {
            lenses: vec![Some("XF35mmF1.4 R".to_string())],
            ..Filter::default()
        };
        assert!(lenses.keeps(&taken(Some("FUJIFILM X-T3"), Some("XF35mmF1.4 R"))));
        assert!(!lenses.keeps(&taken(Some("FUJIFILM X-T3"), None)));

        let people = Filter {
            people: ["Ann".to_string(), "Lou".to_string()].into(),
            ..Filter::default()
        };
        let with = |names: &[&str]| {
            let named: Vec<String> = names.iter().map(|name| name.to_string()).collect();
            people.keeps(&Told {
                people: &named,
                ..told(&nothing)
            })
        };
        assert!(with(&["Lou"]));
        assert!(!with(&["Sam"]));
        assert!(!with(&[]));
    }

    #[test]
    fn a_keyword_is_one_whatever_its_case() {
        let filter = Filter {
            keywords: ["chair", "église"].map(one_case).into(),
            ..Filter::default()
        };
        let kept = |words: &[&str]| {
            let said = Annotations {
                keywords: words.iter().map(|word| word.to_string()).collect(),
                ..Annotations::default()
            };
            filter.keeps(&told(&said))
        };
        assert!(kept(&["tree", "Chair"]));
        assert!(kept(&["Église"]));
        assert!(!kept(&["armchair"]));
        assert!(!kept(&[]));
    }

    #[test]
    fn the_rating_by_rangee_is_not_that_of_the_user() {
        let filter = Filter {
            rated_by_rangee: Some(Rated::AtLeast(4)),
            ..Filter::default()
        };
        let kept = |stars, own_stars| {
            filter.keeps(&Told {
                own_stars,
                ..told(&said(stars, None))
            })
        };
        assert!(kept(0, 4));
        assert!(!kept(5, 3));
    }

    #[test]
    fn every_kind_of_thing_asked_for_must_match() {
        let filter = Filter {
            rated: Some(Rated::AtLeast(4)),
            labels: vec![Some(Label::Green)],
            ..Filter::default()
        };
        assert!(filter.keeps(&told(&said(5, Some(Label::Green)))));
        assert!(!filter.keeps(&told(&said(5, None))));
        assert!(!filter.keeps(&told(&said(1, Some(Label::Green)))));
    }

    #[test]
    fn a_thing_asked_for_twice_is_no_longer_asked_for() {
        let mut wanted = Vec::new();
        toggle(&mut wanted, "Ann");
        toggle(&mut wanted, "Lou");
        toggle(&mut wanted, "Ann");
        assert_eq!(wanted, ["Lou"]);
    }
}
