//! What the storages cost, read from a stand-in for OVH.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use rangee_core::billing::ovh::{Keys, Ovh};
use rangee_core::billing::{Company, Cost};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

/// Far from the clock of the computer.
const ITS_TIME: i64 = 1_000_000_000;

fn keys() -> Keys {
    Keys {
        application: "app".to_string(),
        secret: "hidden".to_string(),
        consumer: "mine".to_string(),
    }
}

/// Answers each question with what `answer` gives for its path, once it is
/// signed as it should. Gives its address.
fn stand_in(answer: impl Fn(&str) -> (u16, Value) + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/1.0", listener.local_addr().unwrap());
    let own = address.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines: Vec<String> = BufReader::new(stream.try_clone().unwrap())
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect();
            let path = lines[0].strip_prefix("GET /1.0").unwrap();
            let path = path.split(' ').next().unwrap();
            let header = |name: &str| {
                let mut pairs = lines[1..].iter().filter_map(|line| line.split_once(": "));
                let found = pairs.find(|(given, _)| given.eq_ignore_ascii_case(name));
                found.map(|(_, value)| value.to_string())
            };
            let (status, body) = if path == "/auth/time" {
                (200, json!(ITS_TIME))
            } else {
                let time = header("X-Ovh-Timestamp").unwrap();
                let late = time.parse::<i64>().unwrap() - ITS_TIME;
                let signed = Sha1::digest(format!("hidden+mine+GET+{own}{path}++{time}"));
                let right = header("X-Ovh-Signature") == Some(format!("$1${}", to_hex(&signed)))
                    && header("X-Ovh-Application").as_deref() == Some("app")
                    && header("X-Ovh-Consumer").as_deref() == Some("mine")
                    && (0..60).contains(&late);
                match right {
                    true => answer(path),
                    false => (400, json!({ "message": "Invalid signature" })),
                }
            };
            let body = body.to_string();
            write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    address
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn usage(from: &str, storage: Value) -> Value {
    json!({
        "period": { "from": from, "to": from },
        "totalPrice": { "currencyCode": "EUR", "value": 99.0 },
        "hourlyUsage": { "storage": storage, "instance": [] },
    })
}

fn line(bucket: Value, region: &str, price: f64) -> Value {
    json!({ "bucketName": bucket, "region": region, "totalPrice": price, "type": "storage-standard" })
}

fn cost(month: &str, container: &str, region: &str, amount: f64, ended: bool) -> Cost {
    Cost {
        month: month.parse().unwrap(),
        container: container.to_string(),
        region: region.to_string(),
        amount,
        currency: "EUR".to_string(),
        ended,
    }
}

#[test]
fn each_container_has_its_cost_for_each_month() {
    let address = stand_in(|path| {
        let answer = match path {
            "/cloud/project" => json!(["one", "idle"]),
            "/cloud/project/one/usage/history" => json!([{ "id": "nov" }, { "id": "oct" }]),
            // Midnight in France, told in universal time.
            "/cloud/project/one/usage/history/oct" => usage(
                "2026-09-30T22:00:00Z",
                json!([line(json!("photos"), "RBX", 1.5)]),
            ),
            "/cloud/project/one/usage/history/nov" => usage(
                "2026-11-01T00:00:00+01:00",
                json!([
                    line(json!("photos"), "RBX", 1.5),
                    // Its files of another class, then what has no name.
                    line(json!("photos"), "RBX", 0.25),
                    line(json!("photos"), "DE", 3.0),
                    line(Value::Null, "RBX", 7.0),
                ]),
            ),
            "/cloud/project/one/usage/current" => usage(
                "2026-12-01T00:00:00+01:00",
                json!([line(json!("photos"), "RBX", 0.5)]),
            ),
            "/cloud/project/idle/usage/history" => json!([]),
            "/cloud/project/idle/usage/current" => {
                let mut nothing = usage("2026-12-01T00:00:00+01:00", Value::Null);
                nothing["hourlyUsage"] = Value::Null;
                nothing
            }
            _ => return (404, json!({ "message": "no such page" })),
        };
        (200, answer)
    });
    let ovh = Ovh::connect(&address, keys(), "rangee-test").unwrap();
    assert_eq!(
        ovh.costs().unwrap(),
        [
            cost("2026-10-01", "photos", "RBX", 1.5, true),
            cost("2026-11-01", "photos", "DE", 3.0, true),
            cost("2026-11-01", "photos", "RBX", 1.75, true),
            cost("2026-12-01", "photos", "RBX", 0.5, false),
        ]
    );
}

#[test]
fn what_ovh_refuses_is_told_in_its_words() {
    let address = stand_in(|_| (403, json!({ "message": "This call has not been granted" })));
    let refused = |keys: Keys| {
        let ovh = Ovh::connect(&address, keys, "rangee-test").unwrap();
        ovh.costs().unwrap_err().to_string()
    };
    assert!(refused(keys()).ends_with("OVH answered 403: This call has not been granted"));
    let wrong = Keys {
        secret: "other".to_string(),
        ..keys()
    };
    assert!(refused(wrong).ends_with("OVH answered 400: Invalid signature"));
}

#[test]
fn the_three_codes_come_back_from_the_keyring() {
    assert!(Keys::parse(&keys().to_text()) == Some(keys()));
    assert!(Keys::parse("a\nb").is_none());
}

#[test]
fn an_answer_without_a_price_is_not_read_as_free() {
    let address = stand_in(|path| {
        let answer = match path {
            "/cloud/project" => json!(["one"]),
            "/cloud/project/one/usage/history" => json!([]),
            _ => usage(
                "2026-12-01T00:00:00+01:00",
                json!([{ "bucketName": "photos", "region": "RBX" }]),
            ),
        };
        (200, answer)
    });
    let ovh = Ovh::connect(&address, keys(), "rangee-test").unwrap();
    assert!(ovh.costs().unwrap_err().to_string().contains("a price"));
}
