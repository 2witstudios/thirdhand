//! What was found out about a step: every risk in it, what it is called and where it leads.

use crate::habit::Habit;
use crate::handing::Given;
use crate::list::distinct;
use crate::place::Site;
use crate::risk::Risk;
use crate::rules::What;
use crate::view::Id;

/// Why a person should decide on something.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Found {
    /// Every risk in it: those of its name first, then those the window speaks of. All of them have to be allowed.
    pub(crate) risks: Vec<Risk>,
    /// What it is called.
    pub(crate) title: String,
    /// What the window says that this agrees to, refuses or is about.
    pub(crate) says: Vec<String>,
    /// What a rule for this button would be for. Nothing if there can't be one.
    pub(crate) habit: Option<Habit>,
    /// The websites it goes to.
    pub(crate) to: Vec<Site>,
    /// Whether a sum in its name is what something costs that is only looked at.
    pub(crate) sale: bool,
    /// What it gives a website, if it can be files.
    pub(crate) given: Option<Given>,
    /// What was chosen for it and never asked about: each with its kinds, as a question says it.
    pub(crate) open: Vec<(Id, String)>,
    /// The file that it is pressed for, as a question says it that is about both.
    pub(crate) with: String,
}

impl Found {
    /// Whether nothing worse is known of it than where it leads, and that the rest isn't known.
    pub(crate) fn is_only_unknown(&self) -> bool {
        self.risks.contains(&Risk::Unclear)
            && self.risks.iter().all(|r| matches!(r, Risk::Unclear | Risk::Unread | Risk::Go))
    }

    /// Whether it gives a website files, and it is known which.
    pub(crate) fn gives_files(&self) -> bool {
        self.given.as_ref().is_some_and(|given| given.files.is_some())
    }

    pub(crate) fn new(risk: Risk, title: impl Into<String>) -> Found {
        Found { risks: vec![risk], title: title.into(), ..Found::default() }
    }

    /// Whether something of what is there may reach others.
    pub(crate) fn reaches(&self) -> bool {
        self.risks.iter().any(|r| matches!(r, Risk::Send | Risk::Share | Risk::Pay | Risk::Publish))
    }

    /// Whether it is a deed that is done to something, which a person has to be told.
    pub(crate) fn acts_on(&self) -> bool {
        self.reaches() || self.risks.contains(&Risk::Delete)
    }

    /// Adds what else it may come to.
    pub(crate) fn takes(&mut self, more: Vec<Found>) {
        for one in more {
            self.risks.extend(one.risks);
            self.says.extend(one.says);
        }
    }

    /// Everything it does. Going to a website that can be told is being there, which is asked by itself.
    pub(crate) fn whats(&self) -> Vec<What> {
        let told = !self.to.contains(&Site::Untold);
        distinct(self.risks.iter().map(|r| if *r == Risk::Go && told { What::Change } else { r.what() }))
    }

    /// Whether something about it couldn't be read, which is more than that it isn't known.
    pub(crate) fn unread(&self) -> bool {
        self.risks.contains(&Risk::Unread)
    }

    /// Nothing if there are no risks. What is only unknown comes last, and each once.
    pub(crate) fn all(mut risks: Vec<Risk>, title: String) -> Option<Found> {
        if risks.contains(&Risk::Unread) {
            risks.push(Risk::Unclear);
        }
        let last = |r: &Risk| matches!(r, Risk::Marked | Risk::Keep | Risk::Unclear | Risk::Unread);
        risks.sort_by_key(|r| if last(r) { *r as u8 } else { 0 });
        (!risks.is_empty()).then(|| Found { risks: distinct(risks), title, ..Found::default() })
    }
}
