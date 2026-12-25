//! Which photos of a page are shown: those of a rating, of a colour label,
//! of a camera or of a person. Nothing is changed of the others.

use crate::xmp::{Annotations, Label};

/// The rating the user gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rated {
    Not,
    AtLeast(u8),
}

/// What a photo must match, every kind of thing asked for. Of several
/// labels, cameras or people, one is enough; none asked for is no
/// condition.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub rated: Option<Rated>,
    /// `None` is a photo without a label.
    pub labels: Vec<Option<Label>>,
    /// The makers and models; `None` is a photo that does not say.
    pub cameras: Vec<Option<String>>,
    pub people: Vec<String>,
}

impl Filter {
    /// Whether every photo is kept.
    pub fn is_empty(&self) -> bool {
        *self == Filter::default()
    }

    /// Whether a photo is kept: what is said of it, what took it and who
    /// was named on it.
    pub fn keeps(&self, said: &Annotations, camera: Option<&str>, people: &[String]) -> bool {
        let rated = match self.rated {
            None => true,
            Some(Rated::Not) => said.stars == 0,
            Some(Rated::AtLeast(stars)) => said.stars >= stars,
        };
        rated
            && (self.labels.is_empty() || self.labels.contains(&said.label))
            && (self.cameras.is_empty()
                || self
                    .cameras
                    .iter()
                    .any(|wanted| wanted.as_deref() == camera))
            && (self.people.is_empty() || self.people.iter().any(|name| people.contains(name)))
    }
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

    #[test]
    fn a_filter_that_asks_for_nothing_keeps_all() {
        let filter = Filter::default();
        assert!(filter.is_empty());
        assert!(filter.keeps(&said(0, None), None, &[]));
    }

    #[test]
    fn a_rating_is_so_many_or_more_or_none() {
        let mut filter = Filter {
            rated: Some(Rated::AtLeast(3)),
            ..Filter::default()
        };
        let kept =
            |filter: &Filter| [0, 2, 3, 5].map(|stars| filter.keeps(&said(stars, None), None, &[]));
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
        assert!(labels.keeps(&said(0, Some(Label::Red)), None, &[]));
        assert!(labels.keeps(&said(0, None), None, &[]));
        assert!(!labels.keeps(&said(0, Some(Label::Blue)), None, &[]));

        let cameras = Filter {
            cameras: vec![Some("FUJIFILM X-T3".to_string()), None],
            ..Filter::default()
        };
        assert!(cameras.keeps(&said(0, None), Some("FUJIFILM X-T3"), &[]));
        assert!(cameras.keeps(&said(0, None), None, &[]));
        assert!(!cameras.keeps(&said(0, None), Some("FUJIFILM X-T30"), &[]));

        let people = Filter {
            people: vec!["Ann".to_string(), "Lou".to_string()],
            ..Filter::default()
        };
        assert!(people.keeps(&said(0, None), None, &["Lou".to_string()]));
        assert!(!people.keeps(&said(0, None), None, &["Sam".to_string()]));
        assert!(!people.keeps(&said(0, None), None, &[]));
    }

    #[test]
    fn every_kind_of_thing_asked_for_must_match() {
        let filter = Filter {
            rated: Some(Rated::AtLeast(4)),
            labels: vec![Some(Label::Green)],
            ..Filter::default()
        };
        assert!(filter.keeps(&said(5, Some(Label::Green)), None, &[]));
        assert!(!filter.keeps(&said(5, None), None, &[]));
        assert!(!filter.keeps(&said(1, Some(Label::Green)), None, &[]));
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
