//! What the companies that hold the storages counted for them, month by
//! month. Each company has its own interface, and a module of its own here:
//! nothing outside of it knows which one answers.

use chrono::NaiveDate;

use crate::Result;

pub mod ovh;

/// What a container cost in a month.
#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    /// The first day of the month.
    pub month: NaiveDate,
    pub container: String,
    /// Where the container is, as the company calls it: two containers of
    /// different regions may have the same name.
    pub region: String,
    pub amount: f64,
    /// The code of its currency, such as EUR.
    pub currency: String,
    /// Whether the month is over: until then, the amount still grows.
    pub ended: bool,
}

/// A company that tells what its containers cost.
pub trait Company {
    /// What every container of the account cost, for each month the company
    /// remembers, the oldest first.
    fn costs(&self) -> Result<Vec<Cost>>;
}
