//! What a write goes by: where it was read, and what stood there. It is read again right before the write, because a
//! plan can be ten minutes old by then: the time the person has for their answer.

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::look::id;
use crate::place::placed;
use crate::told::Told;
use crate::trouble::Trouble;

/// Where something was read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Read {
    /// A list, page by page.
    List(String),
    /// One thing, or none.
    One(String),
}

/// What was there.
#[derive(Clone, PartialEq)]
pub(crate) enum Was {
    /// This thing, with these values under these names.
    Thing(String, Vec<(String, Value)>),
    /// Exactly these, with all that they say. It can hold the demo account, so it is never shown.
    All(Vec<String>),
    /// None that says this under this name.
    Without(&'static str, String),
    /// Exactly these, by id.
    Only(Vec<String>),
    /// A place for pictures: how it is called, Apple's name for it, and the relationship to what is in it. What may be
    /// there, `Told` knows.
    Place(String, String, &'static str),
}

/// Both together.
#[derive(Clone, PartialEq)]
pub(crate) struct Stood(pub(crate) Read, pub(crate) Was);

impl std::fmt::Debug for Stood {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stood({:?})", self.0)
    }
}

impl Stood {
    /// All of these, whatever they say.
    pub(crate) fn all(read: Read, there: &[Value]) -> Stood {
        Stood(read, Was::All(there.iter().map(whole).collect()))
    }

    /// These names of this thing.
    pub(crate) fn thing<'n>(read: Read, thing: &Value, names: impl IntoIterator<Item = &'n str>) -> Stood {
        let values = names.into_iter().map(|n| (n.to_owned(), value(thing, n))).collect();
        Stood(read, Was::Thing(id(thing).to_owned(), values))
    }

    /// Nothing was there.
    pub(crate) fn nothing(path: String) -> Stood {
        Stood(Read::One(path), Was::Only(Vec::new()))
    }

    /// Whether it is still so.
    pub(crate) fn holds(&self, apple: &Apple<'_>, told: Option<&Told>) -> Result<bool, Trouble> {
        let there = match &self.0 {
            Read::List(path) => apple.list(path)?,
            Read::One(path) => Some(apple.read(path)?).filter(|t| !t.is_null()).into_iter().collect(),
        };
        Ok(match &self.1 {
            Was::Thing(this, values) => there
                .iter()
                .find(|t| id(t) == this)
                .is_some_and(|t| values.iter().all(|(name, was)| value(t, name) == *was)),
            Was::All(all) => there.iter().map(whole).eq(all.iter().cloned()),
            Was::Without(name, said) => !there.iter().any(|t| value(t, name) == said.as_str()),
            Was::Only(ids) => there.iter().map(id).eq(ids.iter().map(String::as_str)),
            Was::Place(what, slot, one) => {
                told.is_some_and(|told| told.explains(what, &placed(&there, &[], slot, one)))
            }
        })
    }
}

/// Its id, what it says, and what it is linked to.
fn whole(thing: &Value) -> String {
    let links = thing["relationships"].as_object().into_iter().flatten();
    let links: Vec<_> = links.map(|(name, to)| (name, &to["data"])).filter(|(_, to)| !to.is_null()).collect();
    json!([thing["id"], thing["attributes"], links]).to_string()
}

/// What a thing says under a name, or the id of what it is linked to.
fn value(thing: &Value, name: &str) -> Value {
    let said = &thing["attributes"][name];
    if said.is_null() { thing["relationships"][name]["data"]["id"].clone() } else { said.clone() }
}
