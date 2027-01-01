//! Has a model of Ollama write, correct or explain a script. What it writes
//! is only text: it is read here, and run on no photo of the user.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::Result;
use crate::describe::Describer;
use crate::script::{Asking, Header, Photo, names_of_an_image, run};
use crate::xmp::Annotations;

/// The room for the question and its answer, in tokens: all that a script
/// can use takes a quarter of it.
const ROOM: u32 = 8192;
/// The most the model may write, in tokens.
const LONGEST_ANSWER: u32 = 2500;
/// The longest script a model can write again within [`LONGEST_ANSWER`], in
/// characters.
pub const LONGEST_SCRIPT: usize = 6000;

/// What a photo gives, which its names do not tell: models guess wrong how a
/// date is written, or where the people are.
const SAMPLE: &str = r#"image.filename == "DSCF0012.JPG"
image.exif_datetime_taken == "2026:08:12 20:22:40"
image.exif_model == "X-T5"
image.exif_lens == "XF35mmF1.4 R"
image.country == "Japan"
image.city == "Kyoto"
image.album == "Summer in Japan"
image.people[1] == "Tom"
image.rating == 4
image.red == false
image.title == ""
image.marked == false"#;

/// What models get wrong most, done right.
const DONE_RIGHT: &str = r#"-- Someone is on the photo:
for _, name in ipairs(image.people) do
    if name == "Tom" then
        image.rating = 5
    end
end

-- The parts of the date, as numbers:
local year, month, day, hour = image.exif_datetime_taken:match("(%d+):(%d+):(%d+) (%d+)")
year, month, day, hour = tonumber(year), tonumber(month), tonumber(day), tonumber(hour)"#;

/// Has a word that was given no value be a mistake: Lua reads it as nil, and
/// a misspelt one would go unseen. On the first line of the script, whose
/// lines keep their numbers.
const STRICT: &str = "setmetatable(_G, {__index = function(_, name) \
                      error(name .. \" was given no value\", 2) end}) ";
/// How long a script may take on the photos it is checked on.
const CHECKED_WITHIN: Duration = Duration::from_secs(2);

/// What is asked about a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// A change, or the whole script, in the words of the user.
    Written(String),
    /// Its mistake put right, as Lua told it.
    Corrected(String),
    Explained,
}

/// A script, and what a model is told of it.
pub struct About<'a> {
    pub file: &'a str,
    pub text: &'a str,
    /// All that a script can use, in words.
    pub words: &'a str,
    /// The language to answer in, by its English name.
    pub language: &'a str,
}

/// What the model answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Helped {
    /// The whole script, with what the model says of it.
    Script { text: String, about: String },
    /// No script: an explanation, or why it cannot be done.
    Words(String),
    /// A script with a mistake, told here, even when asked again.
    Wrong(String),
}

/// Asks the model, and once more when its script cannot be used. `None`
/// once `cancel` is set.
pub fn help(
    model: &Describer,
    wanted: &Wanted,
    script: &About,
    cancel: &AtomicBool,
) -> Result<Option<Helped>> {
    let question = question(wanted, script);
    let ask = |prompt: &str| {
        model.ask_until(
            json!({
                "prompt": prompt,
                "options": {
                    "temperature": 0,
                    "num_ctx": ROOM,
                    "num_predict": LONGEST_ANSWER
                }
            }),
            cancel,
        )
    };
    let Some(answer) = ask(&question)? else {
        return Ok(None);
    };
    let (helped, mistake) = match read(wanted, script, &answer) {
        Ok(helped) => return Ok(Some(helped)),
        Err(wrong) => wrong,
    };
    let again = format!(
        "{question}\n\nYou answered this:\n\n```lua\n{helped}\n```\n\nIt cannot be used: \
         {mistake}. Answer again, with this put right."
    );
    let Some(answer) = ask(&again)? else {
        return Ok(None);
    };
    Ok(Some(match read(wanted, script, &answer) {
        Ok(helped) => helped,
        Err((_, mistake)) => Helped::Wrong(mistake),
    }))
}

fn question(wanted: &Wanted, script: &About) -> String {
    let language = script.language;
    let asked = match wanted {
        Wanted::Written(wish) => format!("What the user wants of the script: {wish}"),
        Wanted::Corrected(mistake) => {
            format!("The script fails with this mistake: {mistake}\nPut it right.")
        }
        Wanted::Explained => format!(
            "Explain in {language} what the script does to a photo, in two to five short plain \
             sentences, for someone who does not program. Write no code."
        ),
    };
    let how = match wanted {
        Wanted::Explained => String::new(),
        _ => format!(
            "\n\nAnswer with one short plain sentence in {language} that says what the script \
             does, then the whole script between ```lua and ```. Its first two lines are \
             \"-- name: \" with a short name, and \"-- about: \" with one sentence, both in \
             {language}: keep those of the script as long as they are true. All that the \
             script does now, it must still do, unless the user asks otherwise: \"also\" adds to it. Keep it short and simple. When it cannot be done with what \
             is listed above, say so in one sentence in {language}, and write no script."
        ),
    };
    format!(
        "You help the user of a photo library write a small script in Lua 5.4. The script is run \
         once for each photo the user selected, which is the global variable \"image\": it never \
         loops over photos, and knows nothing of the others. It can reach no file and no \
         network, and cannot delete anything.\n\nAll that a script can use, and nothing else \
         exists:\n\n{}\n\nFor one photo, all of this is true:\n\n{SAMPLE}\n\nTwo things done right:\n\n{DONE_RIGHT}\n\nA photo \"of\" \
         someone has their name in image.people, a list that is empty when nobody is named. \
         Compare names, countries and cities with the exact words of the user: they are written \
         in {language}, with their accents. Use image:run only for a program the user \
         names.\n\nThe script now:\n\n```lua\n{}\n```\n\n{asked}{how}",
        script.words,
        without_notes(script.text).trim_end()
    )
}

/// The script as a model is told it: a script that does nothing yet is all
/// notes, which a model would write again one by one.
fn without_notes(text: &str) -> String {
    let empty = |line: &str| line.trim().is_empty() || line.trim_start().starts_with("--");
    if !text.lines().all(empty) {
        return text.to_string();
    }
    let header = Header::of(text, "");
    [("name", header.name), ("about", header.about)]
        .into_iter()
        .filter(|(_, said)| !said.is_empty())
        .map(|(key, said)| format!("-- {key}: {said}\n"))
        .collect()
}

/// What the model answered; when its script cannot be used, that script and
/// why.
fn read(
    wanted: &Wanted,
    script: &About,
    answer: &str,
) -> std::result::Result<Helped, (String, String)> {
    let answer = answer.trim();
    let Some((before, rest)) = answer.split_once("```") else {
        return match answer.is_empty() {
            true => Err((String::new(), "there is no answer".to_string())),
            false => Ok(Helped::Words(answer.to_string())),
        };
    };
    if *wanted == Wanted::Explained {
        return Ok(Helped::Words(before.trim().to_string()));
    }
    // The name of the language ends with the line.
    let rest = rest.split_once('\n').map_or("", |(_, rest)| rest);
    let Some((text, after)) = rest.split_once("```") else {
        return Err((rest.to_string(), "the script does not end".to_string()));
    };
    let text = format!("{}\n", text.trim());
    check(&text, script.file)
        .and_then(|()| check_programs(&text, wanted, script))
        .and_then(|()| try_out(&text, script.file))
        .map_err(|mistake| (text.clone(), mistake))?;
    let about = match before.trim() {
        "" => after.trim(),
        before => before,
    };
    Ok(Helped::Script {
        text,
        about: about.to_string(),
    })
}

/// The photo of [`SAMPLE`], and one of which little is known.
fn samples() -> [Photo; 2] {
    let text = |text: &str| Some(text.to_string());
    let bare = Photo {
        filename: "DSCF0012.JPG".to_string(),
        taken_at: "2026-08-12T20:22:40".to_string(),
        // For a script that asks for a program: none is run here.
        copy: text("/tmp/DSCF0012.JPG"),
        ..Default::default()
    };
    let known = Photo {
        camera: text("X-T5"),
        lens: text("XF35mmF1.4 R"),
        position: Some((35.0, 135.8)),
        country: text("Japan"),
        city: text("Kyoto"),
        album: text("Summer in Japan"),
        said: Annotations {
            stars: 4,
            people: vec!["Tom".to_string()],
            ..Default::default()
        },
        ..bare.clone()
    };
    [known, bare]
}

/// Runs a script on photos that do not exist, for the mistakes that only
/// show then.
fn try_out(text: &str, file: &str) -> std::result::Result<(), String> {
    let late: Arc<AtomicBool> = Arc::default();
    let (done, waits) = channel::<()>();
    let stops = late.clone();
    thread::spawn(move || {
        if waits.recv_timeout(CHECKED_WITHIN) == Err(RecvTimeoutError::Timeout) {
            stops.store(true, Ordering::Relaxed);
        }
    });
    let ran = run(
        &format!("{STRICT}{text}"),
        file,
        &samples(),
        Asking::Pretended,
        &late,
        &mut |_| {},
    );
    drop(done);
    match ran? {
        Some(_) => Ok(()),
        None => Err("the script does not end".to_string()),
    }
}

/// Reads a script without running it: whether it is Lua, and asks of the
/// photo only what there is.
fn check(text: &str, file: &str) -> std::result::Result<(), String> {
    // On no photo, nothing runs.
    run(
        text,
        file,
        &[],
        Asking::Pretended,
        &Default::default(),
        &mut |_| {},
    )?;
    let known = names_of_an_image();
    let known = |name: String| known.contains(&name);
    let code = code_of(text);
    for (at, _) in code.match_indices("image") {
        let within = |one: char| one.is_alphanumeric() || matches!(one, '_' | '.' | ':');
        if code[..at].ends_with(within) {
            continue;
        }
        let rest = &code[at + "image".len()..];
        let Some(mark) = rest.chars().next().filter(|one| matches!(one, '.' | ':')) else {
            continue;
        };
        let rest = &rest[1..];
        let end = rest
            .find(|one: char| !one.is_alphanumeric() && one != '_')
            .unwrap_or(rest.len());
        let (name, rest) = rest.split_at(end);
        let after = rest.trim_start();
        let changed = after.starts_with('=') && !after.starts_with("==");
        let line = code[..at].matches('\n').count() + 1;
        if !known(format!("image.{name}")) && !known(format!("image:{name}")) {
            return Err(format!("{file}:{line}: image{mark}{name} does not exist"));
        }
        if changed && !known(format!("image.{name} =")) {
            return Err(format!("{file}:{line}: image.{name} cannot be changed"));
        }
    }
    Ok(())
}

/// No program comes from the model: each was in the script, or the user
/// named it.
fn check_programs(text: &str, wanted: &Wanted, script: &About) -> std::result::Result<(), String> {
    let wish = match wanted {
        Wanted::Written(wish) => wish.to_lowercase(),
        Wanted::Corrected(_) | Wanted::Explained => String::new(),
    };
    let refused = || Err("image:run is given a program the user did not name".to_string());
    // Written in any other way, the program could not be read here.
    let code = code_of(text);
    let called = code
        .split(|one: char| !one.is_alphanumeric() && one != '_')
        .filter(|word| *word == "run")
        .count();
    if called != code.matches("image:run").count()
        || text.contains("\"run\"")
        || text.contains("'run'")
    {
        return refused();
    }
    for (at, call) in text.match_indices("image:run") {
        let rest = text[at + call.len()..].trim_start_matches(['(', ' ']);
        let program = rest
            .strip_prefix(['"', '\''])
            .and_then(|rest| rest.split(['"', '\'']).next())
            .unwrap_or_default();
        let named = wish
            .split(|one: char| !one.is_alphanumeric() && !matches!(one, '-' | '_' | '.' | '/'))
            .any(|word| word.trim_end_matches('.') == program.to_lowercase());
        let there = [format!("\"{program}\""), format!("'{program}'")]
            .iter()
            .any(|quoted| script.text.contains(quoted));
        if program.is_empty() || !(named || there) {
            return refused();
        }
    }
    Ok(())
}

/// The script with its notes and its texts blank, on the same lines.
pub(crate) fn code_of(text: &str) -> String {
    let mut code = String::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let long = |from: &str| from.starts_with("[[").then(|| from.find("]]")).flatten();
        let skipped = if let Some(note) = rest.strip_prefix("--") {
            match long(note) {
                Some(end) => 2 + end + 2,
                None => rest.find('\n').unwrap_or(rest.len()),
            }
        } else if let Some(end) = long(rest) {
            end + 2
        } else if matches!(first, '"' | '\'') {
            let mut escaped = false;
            let end = rest[1..].find(|one| {
                let ends = one == first && !escaped;
                escaped = one == '\\' && !escaped;
                ends
            });
            end.map_or(rest.len(), |end| end + 2)
        } else {
            code.push(first);
            rest = &rest[first.len_utf8()..];
            continue;
        };
        code.extend(rest[..skipped].chars().filter(|one| *one == '\n'));
        code.push(' ');
        rest = &rest[skipped..];
    }
    code
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    const FILE: &str = "a.lua";

    fn about(text: &str) -> About<'_> {
        About {
            file: FILE,
            text,
            words: "image.rating: your hearts",
            language: "French",
        }
    }

    /// A stand-in for Ollama that gives these answers, one each time it is
    /// asked, and then what it was asked.
    fn stand_in(answers: &'static [&'static str]) -> (Describer, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let served = thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut got = Vec::new();
                let mut part = [0; 4096];
                let whole = loop {
                    let read = stream.read(&mut part).unwrap();
                    got.extend_from_slice(&part[..read]);
                    let text = String::from_utf8_lossy(&got).into_owned();
                    if let Some((_, body)) = text.split_once("\r\n\r\n")
                        && serde_json::from_str::<serde_json::Value>(body).is_ok()
                    {
                        break body.to_string();
                    }
                };
                asked.push(whole);
                let mut body = String::new();
                for part in answer.split_inclusive(' ') {
                    body += &format!("{}\n", json!({ "response": part, "done": false }));
                }
                body += &format!("{}\n", json!({ "response": "", "done": true }));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            asked
        });
        (Describer::new(&address, "a-model", "French"), served)
    }

    fn written(wish: &str) -> Wanted {
        Wanted::Written(wish.to_string())
    }

    #[test]
    fn a_script_is_read_with_what_is_said_of_it() {
        let (model, served) = stand_in(&["Cinq cœurs.\n\n```lua\nimage.rating = 5\n```\n"]);
        let helped = help(
            &model,
            &written("five hearts"),
            &about("print(1)\n"),
            &AtomicBool::new(false),
        );
        assert_eq!(
            helped.unwrap(),
            Some(Helped::Script {
                text: "image.rating = 5\n".to_string(),
                about: "Cinq cœurs.".to_string(),
            })
        );
        let asked = served.join().unwrap().remove(0);
        for told in ["five hearts", "print(1)", "your hearts", "French"] {
            assert!(asked.contains(told), "{told} is not told");
        }
    }

    #[test]
    fn a_script_with_a_mistake_is_asked_for_once_more() {
        let (model, served) = stand_in(&[
            "A.\n```lua\nimage.tags = {}\n```",
            "B.\n```lua\nimage:mark()\n```",
        ]);
        let helped = help(&model, &written("x"), &about(""), &AtomicBool::new(false));
        assert!(matches!(helped.unwrap(), Some(Helped::Script { about, .. }) if about == "B."));
        let asked = served.join().unwrap().remove(1);
        assert!(asked.contains("image.tags does not exist"));
    }

    #[test]
    fn two_mistakes_are_told_and_no_script_is_given() {
        let (model, _) = stand_in(&["```lua\nif\n```", "```lua\nimage.album = 1\n```"]);
        let helped = help(&model, &written("x"), &about(""), &AtomicBool::new(false));
        assert_eq!(
            helped.unwrap(),
            Some(Helped::Wrong(
                "a.lua:1: image.album cannot be changed".to_string()
            ))
        );
    }

    #[test]
    fn once_stopped_nothing_is_given() {
        let (model, _) = stand_in(&["```lua\nimage.rating = 5\n```"]);
        let helped = help(&model, &written("x"), &about(""), &AtomicBool::new(true));
        assert_eq!(helped.unwrap(), None);
    }

    #[test]
    fn an_explanation_is_no_script() {
        let said = read(&Wanted::Explained, &about(""), "Il donne 5 cœurs.");
        assert_eq!(said, Ok(Helped::Words("Il donne 5 cœurs.".to_string())));
    }

    #[test]
    fn a_script_cut_short_is_not_taken() {
        let said = read(&written("x"), &about(""), "A.\n```lua\nimage.rating = 5");
        assert!(said.is_err());
    }

    #[test]
    fn only_what_is_asked_of_the_photo_is_checked() {
        for good in [
            "print(\"image.png\", 'it\\'s image.jpg') -- image.nothing",
            "--[[ image.nothing\nimage.none ]] image.rating = 5",
            "local t = [[image.nothing]]",
            "if image.album == \"a\" then image:move_to(\"b\") end",
            "local my_image = {} my_image.size = 3",
            "print(image.filename:lower())",
        ] {
            assert_eq!(check(good, FILE), Ok(()), "{good}");
        }
        assert_eq!(
            check("-- a\nprint(\"b\")\nimage:delete()", FILE),
            Err("a.lua:3: image:delete does not exist".to_string())
        );
    }

    #[test]
    fn a_program_the_user_did_not_name_is_refused() {
        let runs = |program: &str| format!("image:run(\"{program}\", image.copy)");
        let script = about("image:run('gimp', image.copy)");
        let check = |program, wish: &str| check_programs(&runs(program), &written(wish), &script);
        assert!(check("rm", "remove the raw files").is_err());
        assert!(check("rm", "in the form of a list").is_err());
        assert!(check("cp", "copy them with cp.").is_ok());
        assert!(check("gimp", "anything").is_ok());
        assert!(check_programs("image:run(image.title)", &written("cp"), &script).is_err());
        // Ways around that models found, or could.
        for hidden in [
            "pcall(image.run, \"rm\", image.filename)",
            "local photo = image photo:run(\"rm\")",
            "image[\"run\"](image, \"rm\")",
            "image : run(\"rm\")",
        ] {
            let checked = check_programs(hidden, &written("remove the files"), &script);
            assert!(checked.is_err(), "{hidden}");
        }
        assert!(check_programs("print(\"a run\") local runs = 1", &written("x"), &script).is_ok());
    }

    #[test]
    fn mistakes_that_show_only_when_it_runs_are_found() {
        assert_eq!(try_out(DONE_RIGHT, FILE), Ok(()));
        assert_eq!(try_out("local a = 1\nb = a\nprint(b)", FILE), Ok(()));
        for (wrong, told) in [
            (
                "-- a\nprint(misspelt)",
                "a.lua:2: misspelt was given no value",
            ),
            (
                "print(\"a\" .. image.city)",
                "a.lua:1: attempt to concatenate",
            ),
            ("while true do end", "the script does not end"),
        ] {
            let error = try_out(wrong, FILE).unwrap_err();
            assert!(error.starts_with(told), "{error}");
        }
    }

    #[test]
    fn the_sample_told_to_a_model_is_what_a_photo_gives() {
        let [photo, _] = samples();
        for line in SAMPLE.lines() {
            let ran = run(
                &format!("assert({line})"),
                FILE,
                std::slice::from_ref(&photo),
                Asking::Off,
                &Default::default(),
                &mut |_| {},
            );
            assert!(ran.is_ok(), "{line}");
        }
    }

    #[test]
    fn the_notes_of_a_new_script_are_not_told() {
        let new = "-- name: A\n-- about: B\n\n-- image.rating = 4\n";
        assert_eq!(without_notes(new), "-- name: A\n-- about: B\n");
        let begun = "-- name: A\n-- a note\nprint(1)\n";
        assert_eq!(without_notes(begun), begun);
    }
}
