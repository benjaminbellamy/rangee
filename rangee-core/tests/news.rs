//! Messages from the website, read from a stand-in for it.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use chrono::NaiveDate;
use rangee_core::news::{Kind, News, news_in, read};
use serde_json::{Value, json};

const LANGUAGES: [&str; 6] = ["en", "fr", "de", "es", "it", "nl"];

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

/// A message with this in it as well.
fn message(more: Value) -> Value {
    let mut message = json!({
        "id": "a",
        "date": "2026-12-29T00:10:00+01:00",
        "title": { "en": "Hello", "fr": "Bonjour" },
        "text": { "en": "Some words" },
    });
    for (name, value) in more.as_object().unwrap() {
        message[name] = value.clone();
    }
    message
}

fn news(message: Value) -> rangee_core::Result<Vec<News>> {
    news_in(&json!({ "messages": [message] }).to_string())
}

fn only(message: Value) -> News {
    news(message).unwrap().remove(0)
}

/// Answers one question with this, and gives what was asked.
fn website(status: &str, body: String) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/messages.json", listener.local_addr().unwrap());
    let status = status.to_string();
    let asked = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let lines = BufReader::new(stream.try_clone().unwrap()).lines();
        let asked = lines
            .map(Result::unwrap)
            .take_while(|line| !line.is_empty())
            .collect();
        let size = body.len();
        // rangée may stop reading a file that is too large.
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{body}"
        );
        asked
    });
    (address, asked)
}

#[test]
fn the_file_of_the_website_is_right_and_in_all_languages() {
    let messages = news_in(include_str!("../../website/messages.json")).unwrap();
    for message in &messages {
        for language in LANGUAGES {
            assert!(message.title.is_in(language), "{} {language}", message.id);
            assert!(message.text.is_in(language), "{} {language}", message.id);
        }
    }
}

#[test]
fn messages_are_read_and_nothing_is_told_of_the_user() {
    let file = json!({ "messages": [message(json!({ "kind": "important" }))] });
    let (address, asked) = website("200 OK", file.to_string());
    let messages = read(&address, "rangee").unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(
        (messages[0].id.as_str(), messages[0].kind),
        ("a", Kind::Important)
    );
    let asked = asked.join().unwrap();
    assert_eq!(asked[0], "GET /messages.json HTTP/1.1");
    let mut names: Vec<String> = asked[1..]
        .iter()
        .map(|line| line.split(':').next().unwrap().to_lowercase())
        .collect();
    names.sort();
    assert_eq!(names, ["accept", "accept-encoding", "host", "user-agent"]);
    assert!(
        asked
            .iter()
            .any(|line| line.to_lowercase() == "user-agent: rangee")
    );
}

#[test]
fn a_missing_or_too_large_file_is_an_error() {
    let (address, _) = website("404 Not Found", String::new());
    assert!(read(&address, "rangee").is_err());
    let long = message(json!({ "text": { "en": "a".repeat(300 * 1024) } }));
    let (address, _) = website("200 OK", json!({ "messages": [long] }).to_string());
    assert!(read(&address, "rangee").is_err());
}

#[test]
fn english_is_shown_where_a_language_is_missing() {
    let news = only(message(json!({})));
    assert_eq!(news.title.said_in("fr"), "Bonjour");
    assert_eq!(news.title.said_in("nl"), "Hello");
    assert_eq!(news.text.said_in("fr"), "Some words");
}

#[test]
fn a_new_version_is_told_to_older_ones_only() {
    let news = only(message(json!({ "kind": "version", "below": "0.10.0" })));
    let today = day("2027-01-01");
    assert_eq!(news.kind, Kind::Version);
    assert!(news.is_for("0.9.0", today).unwrap());
    assert!(!news.is_for("0.10.0", today).unwrap());
    assert!(!news.is_for("1.0.0", today).unwrap());
}

#[test]
fn a_message_is_shown_until_its_last_day() {
    let news = only(message(json!({ "until": "2027-01-31" })));
    assert!(news.is_for("0.1.0", day("2027-01-31")).unwrap());
    assert!(!news.is_for("0.1.0", day("2027-02-01")).unwrap());
}

#[test]
fn a_kind_of_later_versions_is_news() {
    assert_eq!(only(message(json!({ "kind": "party" }))).kind, Kind::News);
}

#[test]
fn a_message_says_when_it_was_written() {
    let news = only(message(json!({})));
    assert_eq!(news.date.to_rfc3339(), "2026-12-28T23:10:00+00:00");
}

#[test]
fn two_messages_with_one_id_are_refused() {
    let file = |second: &str| {
        let messages = [message(json!({})), message(json!({ "id": second }))];
        news_in(&json!({ "messages": messages }).to_string())
    };
    assert_eq!(file("b").unwrap().len(), 2);
    assert!(file("a").unwrap_err().to_string().contains("\"a\""));
}

#[test]
fn a_wrong_message_is_refused() {
    for wrong in [
        json!({ "id": "" }),
        json!({ "date": null }),
        json!({ "date": "2026-12-29" }),
        json!({ "title": { "fr": "Bonjour" } }),
        json!({ "text": "Some words" }),
        json!({ "link": "http://example.org" }),
        json!({ "link": "javascript:alert(1)" }),
        json!({ "until": "soon" }),
        json!({ "below": "next" }),
    ] {
        assert!(news(message(wrong.clone())).is_err(), "{wrong}");
    }
    assert!(news(message(json!({ "link": "https://example.org" }))).is_ok());
    assert!(news_in("{}").is_err());
    assert!(news_in("<html>").is_err());
}
