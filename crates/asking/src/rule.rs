//! The rule that an answer for good makes.

use serde_json::{Value, json};

use crate::flat::flat;

/// The rule that an "always" or "never" makes, without its answer: for a kind of step, a place, or both.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Rule {
    /// This kind of step, anywhere.
    Step(String),
    /// Everything in this place.
    Place(Place),
    /// This kind of step in this place, and only with this button if one is named.
    Both(String, Place, Option<Button>),
}

/// One button.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Button {
    /// Its name, as the app shows it.
    pub control: String,
    /// All that was filled in, chosen and standing around it, for an "always". It is never cut.
    pub exactly: Option<String>,
}

/// Where a rule counts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Place {
    /// An app: the system's own name for it, and the one it shows, which any program can choose.
    App(String, String),
    /// A website, by its exact host.
    Site(String),
}

impl Rule {
    pub(crate) fn shown(&self) -> Value {
        let (what, place, button) = match self {
            Rule::Step(what) => (Some(what), None, None),
            Rule::Place(place) => (None, Some(place), None),
            Rule::Both(what, place, button) => (Some(what), Some(place), button.as_ref()),
        };
        let mut rule = match place {
            None => json!({}),
            Some(Place::App(id, name)) => json!({"app": id, "app_name": flat(name)}),
            Some(Place::Site(host)) => json!({"site": host}),
        };
        for (name, value) in [
            ("what", what),
            ("control", button.map(|b| &b.control)),
            ("exactly", button.and_then(|b| b.exactly.as_ref())),
        ] {
            if let Some(value) = value {
                rule[name] = json!(value);
            }
        }
        rule
    }
}
