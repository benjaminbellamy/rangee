//! Whose face each clear face of the drive is: the person the user named
//! it, a person it may be, or a group of faces that look like one
//! another and that nobody named yet. Only the user names a face.

use crate::faces::{SIGNATURE_LENGTH, Signature, likeness};

/// How alike a face must be to the faces of a named person to be shown
/// as maybe theirs: the limit OpenCV gives for its model.
pub const MAYBE_LIMIT: f32 = 0.363;
/// How alike a face must be to the middle of a group to join it. Higher
/// than for a maybe: nobody looks at a group face by face, and the
/// middle of many faces is closer to each than two faces are to each
/// other.
pub const GROUP_LIMIT: f32 = 0.5;
/// A face is compared with this many of the faces of a person, those it
/// is most like: a person seen from the side and from the front is one.
const FACES_COMPARED: usize = 3;

/// What is known of a clear face.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    /// The person the user named it; empty when they did not.
    pub person: String,
    /// The people the user said it is not.
    pub refused: Vec<String>,
    /// Whether the user set it aside: not a face, or nobody to name.
    pub ignored: bool,
    pub signature: Signature,
}

/// Where a face stands among people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    Ignored,
    Named(String),
    /// Looks like the faces of this person: for the user to confirm.
    Maybe(String),
    /// Among faces nobody named that look like one another, the largest
    /// group first, numbered from 0; a face like no other is alone in its
    /// group.
    Group(usize),
}

/// The names given to faces, each once, sorted.
fn names(faces: &[Known]) -> Vec<&str> {
    let mut names: Vec<&str> = faces
        .iter()
        .filter(|face| !face.ignored && !face.person.is_empty())
        .map(|face| face.person.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The person an unnamed face is most like, if alike enough: compared
/// with the faces of each person it is most like, never with a person the
/// user said it is not.
fn maybe<'a>(face: &Known, faces: &'a [Known], names: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<(f32, &str)> = None;
    for name in names {
        if face.refused.iter().any(|refused| refused == name) {
            continue;
        }
        let mut alike: Vec<f32> = faces
            .iter()
            .filter(|other| !other.ignored && other.person == *name)
            .map(|other| likeness(&face.signature, &other.signature))
            .collect();
        alike.sort_by(|a, b| b.total_cmp(a));
        alike.truncate(FACES_COMPARED);
        let mean = alike.iter().sum::<f32>() / alike.len() as f32;
        if mean >= MAYBE_LIMIT && best.is_none_or(|(most, _)| mean > most) {
            best = Some((mean, name));
        }
    }
    best.map(|(_, name)| name)
}

/// A group being made: its faces, by their place in the list, and the
/// sum of their signatures, which points to its middle.
struct Gathered {
    faces: Vec<usize>,
    sum: [f32; SIGNATURE_LENGTH],
}

impl Gathered {
    /// How alike a signature is to the middle of the group.
    fn likeness(&self, signature: &Signature) -> f32 {
        let length = self
            .sum
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            .sqrt();
        likeness(&self.sum, signature) / length.max(f32::MIN_POSITIVE)
    }

    fn take(&mut self, face: usize, signature: &Signature) {
        self.faces.push(face);
        for (sum, value) in self.sum.iter_mut().zip(signature) {
            *sum += value;
        }
    }

    fn middle(&self) -> Signature {
        let length = self
            .sum
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            .sqrt();
        self.sum.map(|value| value / length.max(f32::MIN_POSITIVE))
    }
}

/// Where each face stands, in the order given. The same faces in the same
/// order stand the same.
pub fn sort_out(faces: &[Known]) -> Vec<Standing> {
    let names = names(faces);
    let mut standings: Vec<Option<Standing>> = faces
        .iter()
        .map(|face| {
            if face.ignored {
                Some(Standing::Ignored)
            } else if !face.person.is_empty() {
                Some(Standing::Named(face.person.clone()))
            } else {
                maybe(face, faces, &names).map(|name| Standing::Maybe(name.to_string()))
            }
        })
        .collect();

    // The others join the group whose middle they are most like, or start
    // one: each face is compared with the groups, not with every face.
    let mut groups: Vec<Gathered> = Vec::new();
    for (index, face) in faces.iter().enumerate() {
        if standings[index].is_some() {
            continue;
        }
        let closest = groups
            .iter()
            .enumerate()
            .map(|(group, gathered)| (gathered.likeness(&face.signature), group))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match closest {
            Some((alike, group)) if alike >= GROUP_LIMIT => {
                groups[group].take(index, &face.signature)
            }
            _ => {
                let mut gathered = Gathered {
                    faces: Vec::new(),
                    sum: [0.0; SIGNATURE_LENGTH],
                };
                gathered.take(index, &face.signature);
                groups.push(gathered);
            }
        }
    }
    // Groups started apart whose middles came close are one.
    loop {
        let mut closest: Option<(f32, usize, usize)> = None;
        for a in 0..groups.len() {
            for b in 0..a {
                let alike = groups[a].likeness(&groups[b].middle());
                if alike >= GROUP_LIMIT && closest.is_none_or(|(most, _, _)| alike > most) {
                    closest = Some((alike, a, b));
                }
            }
        }
        let Some((_, a, b)) = closest else {
            break;
        };
        let joined = groups.swap_remove(a);
        for face in joined.faces {
            groups[b].take(face, &faces[face].signature);
        }
    }
    for group in &mut groups {
        group.faces.sort_unstable();
    }
    groups.sort_by_key(|group| (std::cmp::Reverse(group.faces.len()), group.faces[0]));
    for (number, group) in groups.iter().enumerate() {
        for face in &group.faces {
            standings[*face] = Some(Standing::Group(number));
        }
    }
    standings
        .into_iter()
        .map(|standing| standing.expect("every face stands somewhere"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A signature that points mostly along one of the 128 directions,
    /// and a little along another: faces along the same direction are
    /// alike, more so when `aside` is the same.
    fn signature(along: usize, aside: usize) -> Signature {
        let mut signature = [0.0; SIGNATURE_LENGTH];
        signature[along] = 0.9;
        signature[64 + aside] = (1.0f32 - 0.81).sqrt();
        signature
    }

    fn face(person: &str, along: usize, aside: usize) -> Known {
        Known {
            person: person.to_string(),
            refused: Vec::new(),
            ignored: false,
            signature: signature(along, aside),
        }
    }

    #[test]
    fn faces_nobody_named_are_grouped_by_likeness_the_largest_group_first() {
        let faces = [
            face("", 0, 0),
            face("", 1, 0),
            face("", 1, 1),
            face("", 2, 0),
            face("", 1, 2),
        ];
        assert_eq!(
            sort_out(&faces),
            [
                Standing::Group(1),
                Standing::Group(0),
                Standing::Group(0),
                Standing::Group(2),
                Standing::Group(0),
            ]
        );
    }

    #[test]
    fn a_face_like_those_of_a_named_person_is_maybe_theirs() {
        let mut faces = vec![
            face("Sarah", 0, 0),
            face("Sarah", 0, 1),
            face("Lou", 1, 0),
            face("", 0, 2),
            face("", 1, 1),
            face("", 2, 0),
        ];
        assert_eq!(
            sort_out(&faces),
            [
                Standing::Named("Sarah".to_string()),
                Standing::Named("Sarah".to_string()),
                Standing::Named("Lou".to_string()),
                Standing::Maybe("Sarah".to_string()),
                Standing::Maybe("Lou".to_string()),
                Standing::Group(0),
            ]
        );

        // Once the user said it is not Sarah, it is not proposed again.
        faces[3].refused = vec!["Sarah".to_string()];
        assert_eq!(sort_out(&faces)[3], Standing::Group(0));
        // A face set aside stands nowhere else, named or not.
        faces[0].ignored = true;
        faces[4].ignored = true;
        let standings = sort_out(&faces);
        assert_eq!(standings[0], Standing::Ignored);
        assert_eq!(standings[4], Standing::Ignored);
    }

    #[test]
    fn nothing_is_named_without_the_user() {
        let faces = [face("Sarah", 0, 0), face("", 0, 0)];
        // The very same face is still only maybe hers.
        assert_eq!(sort_out(&faces)[1], Standing::Maybe("Sarah".to_string()));
    }
}
