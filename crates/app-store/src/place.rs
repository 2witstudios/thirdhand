//! A place for pictures or films: what is in it, and what will be. They are told apart by Apple's id, which stands for
//! one file with one content. A file's name says nothing: whoever writes the brief chooses it.

use serde_json::{Value, json};

use crate::look::id;

/// One of them, as it lies in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    /// Of its being there.
    pub(crate) id: String,
    /// Of the file in the app's library.
    pub(crate) asset: String,
    /// Its file name and id, for people.
    pub(crate) shown: String,
}

/// One place of one language.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    /// Such as `en-US screenshots IPHONE_65`.
    pub(crate) what: String,
    /// The language's texts that it belongs to. None while Apple has yet to make them.
    pub(crate) of: Option<String>,
    /// What is in it.
    pub(crate) have: Vec<Placed>,
    /// What will be, by the id in the library. None for a file that isn't there yet, and so isn't in `have` either.
    pub(crate) want: Vec<Option<String>>,
}

impl Place {
    /// Those that go. One that is there twice goes once.
    fn stay(&self) -> Vec<&str> {
        let mut stay: Vec<&str> = Vec::new();
        for placed in &self.have {
            let asset = placed.asset.as_str();
            if self.want.iter().flatten().any(|w| w == asset) && !stay.contains(&asset) {
                stay.push(asset);
            }
        }
        stay
    }

    /// How many go.
    pub(crate) fn gone(&self) -> usize {
        self.have.len() - self.stay().len()
    }

    /// How many come.
    pub(crate) fn come(&self) -> usize {
        self.want.len() - self.stay().len()
    }

    /// Whether those that stay change their order.
    pub(crate) fn mixed(&self) -> bool {
        let stay = self.stay();
        !self.want.iter().flatten().map(String::as_str).filter(|w| stay.contains(w)).eq(stay.iter().copied())
    }

    /// What was in it, for people.
    pub(crate) fn shown(&self) -> Value {
        json!(self.have.iter().map(|p| &p.shown).collect::<Vec<_>>())
    }
}

/// What a list of Apple's has in this slot, in order. `with` has the files.
pub(crate) fn placed(there: &[Value], with: &[Value], slot: &str, one: &str) -> Vec<Placed> {
    let here = there.iter().filter(|p| p["attributes"]["placementGroup"] == slot);
    here.map(|p| {
        let asset = p["relationships"][one]["data"]["id"].as_str().unwrap_or("").to_owned();
        Placed { id: id(p).to_owned(), shown: shown(&asset, with), asset }
    })
    .collect()
}

/// A picture's file name and id, by which it is found again in the app's library. It stays there when it is taken out.
pub(crate) fn shown<'a>(asset: &str, among: impl IntoIterator<Item = &'a Value>) -> String {
    let there = among.into_iter().find(|a| id(a) == asset);
    let name = there.and_then(|a| a["attributes"]["fileName"].as_str()).unwrap_or("a picture");
    format!("{name} ({asset})")
}
