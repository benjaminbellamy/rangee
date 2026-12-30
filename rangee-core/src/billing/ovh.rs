//! The costs OVH counted, through the interface it describes at
//! <https://eu.api.ovh.com/1.0/cloud.json>. Only reads.

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, TimeDelta, Utc};
use serde_json::Value;
use sha1::{Digest, Sha1};

use super::{Company, Cost};
use crate::hash::to_hex;
use crate::{Error, Result};

/// Where OVH answers for its accounts of Europe.
pub const ADDRESS: &str = "https://api.eu.ovhcloud.com/1.0";
const TIMEOUT: Duration = Duration::from_secs(30);

/// What OVH gives for rangée to read the costs of an account.
#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    pub application: String,
    pub secret: String,
    pub consumer: String,
}

impl Keys {
    /// As the keyring holds them.
    pub fn to_text(&self) -> String {
        format!("{}\n{}\n{}", self.application, self.secret, self.consumer)
    }

    pub fn parse(text: &str) -> Option<Keys> {
        let mut lines = text.lines().map(str::to_string);
        Some(Keys {
            application: lines.next()?,
            secret: lines.next()?,
            consumer: lines.next()?,
        })
    }
}

pub struct Ovh {
    agent: ureq::Agent,
    address: String,
    keys: Keys,
    /// The clock of OVH less the one of the computer, in seconds: a question
    /// signed at another time than its own is refused.
    ahead: i64,
}

fn failed(error: ureq::Error) -> Error {
    Error::Billing(error.to_string())
}

fn unexpected(what: &str) -> Error {
    Error::Billing(format!("OVH answered without {what}"))
}

fn list<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>> {
    value.as_array().ok_or_else(|| unexpected(what))
}

fn text<'a>(value: &'a Value, what: &str) -> Result<&'a str> {
    value.as_str().ok_or_else(|| unexpected(what))
}

/// The month a period of use is about, by its first day.
fn month_of(usage: &Value) -> Result<NaiveDate> {
    let from = text(&usage["period"]["from"], "the dates of a month")?;
    let from = DateTime::parse_from_rfc3339(from)
        .map_err(|error| Error::Billing(format!("{from:?}: {error}")))?;
    // Midnight in France is still the day before in universal time.
    let day = (from + TimeDelta::hours(12)).date_naive();
    day.with_day(1)
        .ok_or_else(|| unexpected("the dates of a month"))
}

/// The containers in what was used of a project in a month. One has a line
/// for each class of storage its files are in.
fn containers_in(usage: &Value, ended: bool) -> Result<Vec<Cost>> {
    let month = month_of(usage)?;
    let currency = text(&usage["totalPrice"]["currencyCode"], "a currency")?;
    let mut amounts: BTreeMap<(&str, &str), f64> = BTreeMap::new();
    // Neither is there in a project that stored nothing.
    let lines = usage["hourlyUsage"]["storage"].as_array();
    for line in lines.into_iter().flatten() {
        // Some storage of OVH is counted for a whole region.
        let Some(container) = line["bucketName"].as_str().filter(|name| !name.is_empty()) else {
            continue;
        };
        let region = text(&line["region"], "a region")?;
        let price = line["totalPrice"].as_f64();
        *amounts.entry((container, region)).or_default() +=
            price.ok_or_else(|| unexpected("a price"))?;
    }
    let cost = |((container, region), amount): ((&str, &str), f64)| Cost {
        month,
        container: container.to_string(),
        region: region.to_string(),
        amount,
        currency: currency.to_string(),
        ended,
    };
    Ok(amounts.into_iter().map(cost).collect())
}

impl Ovh {
    /// Reaches the account these keys were made in. `identity` names the
    /// application, as all programs that read a page do.
    pub fn connect(address: &str, keys: Keys, identity: &str) -> Result<Ovh> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .user_agent(identity)
            .timeout_global(Some(TIMEOUT))
            .https_only(address.starts_with("https://"))
            // What OVH says is wrong is in what it answers.
            .http_status_as_error(false)
            .build()
            .into();
        let mut ovh = Ovh {
            agent,
            address: address.trim_end_matches('/').to_string(),
            keys,
            ahead: 0,
        };
        let time = ovh.answer_to(ovh.agent.get(format!("{}/auth/time", ovh.address)))?;
        let time = time.as_i64().ok_or_else(|| unexpected("its time"))?;
        ovh.ahead = time - Utc::now().timestamp();
        Ok(ovh)
    }

    fn answer_to(
        &self,
        question: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
    ) -> Result<Value> {
        let mut response = question.call().map_err(failed)?;
        let status = response.status().as_u16();
        let answer = response.body_mut().read_to_string().map_err(failed)?;
        let answer: Option<Value> = serde_json::from_str(&answer).ok();
        if !(200..300).contains(&status) {
            let why = answer
                .as_ref()
                .and_then(|answer| answer["message"].as_str());
            return Err(Error::Billing(match why {
                Some(why) => format!("OVH answered {status}: {why}"),
                None => format!("OVH answered {status}"),
            }));
        }
        answer.ok_or_else(|| unexpected("anything that can be read"))
    }

    /// Asks with the signature OVH wants: it proves the secret without
    /// sending it.
    fn get(&self, path: &str) -> Result<Value> {
        let address = format!("{}{path}", self.address);
        let time = (Utc::now().timestamp() + self.ahead).to_string();
        let Keys {
            application,
            secret,
            consumer,
        } = &self.keys;
        let signed = Sha1::digest(format!("{secret}+{consumer}+GET+{address}++{time}"));
        self.answer_to(
            self.agent
                .get(&address)
                .header("X-Ovh-Application", application)
                .header("X-Ovh-Consumer", consumer)
                .header("X-Ovh-Timestamp", &time)
                .header("X-Ovh-Signature", format!("$1${}", to_hex(&signed))),
        )
    }
}

impl Company for Ovh {
    fn costs(&self) -> Result<Vec<Cost>> {
        let mut costs = Vec::new();
        for project in list(&self.get("/cloud/project")?, "its projects")? {
            let usage = format!("/cloud/project/{}/usage", text(project, "a project")?);
            for past in list(&self.get(&format!("{usage}/history"))?, "the past months")? {
                let id = text(&past["id"], "the name of a month")?;
                let month = self.get(&format!("{usage}/history/{id}"))?;
                costs.extend(containers_in(&month, true)?);
            }
            costs.extend(containers_in(
                &self.get(&format!("{usage}/current"))?,
                false,
            )?);
        }
        costs.sort_by(|one, other| {
            (one.month, &one.container).cmp(&(other.month, &other.container))
        });
        Ok(costs)
    }
}
