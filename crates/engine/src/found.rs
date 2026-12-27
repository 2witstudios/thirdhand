//! What was found out about a step: every risk in it, what it is called and where it leads.

use crate::habit::Habit;
use crate::place::Site;
use crate::risk::Risk;
use crate::rules::What;

/// Why a person should decide on something.
#[derive(Clone, PartialEq, Debug)]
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
}

impl Found {
    /// Whether nothing worse is known of it than where it leads, and that the rest isn't known.
    pub(crate) fn is_only_unknown(&self) -> bool {
        self.risks.contains(&Risk::Unclear)
            && self.risks.iter().all(|r| matches!(r, Risk::Unclear | Risk::Unread | Risk::Go))
    }

    pub(crate) fn new(risk: Risk, title: impl Into<String>) -> Found {
        Found {
            risks: vec![risk],
            title: title.into(),
            says: Vec::new(),
            habit: None,
            to: Vec::new(),
            sale: false,
        }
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
        let mut whats: Vec<What> = Vec::new();
        for risk in &self.risks {
            let told = !self.to.contains(&Site::Untold);
            let what = if *risk == Risk::Go && told { What::Change } else { risk.what() };
            if !whats.contains(&what) {
                whats.push(what);
            }
        }
        whats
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
        let last = |r: &Risk| matches!(r, Risk::Marked | Risk::Unclear | Risk::Unread);
        risks.sort_by_key(|r| if last(r) { *r as u8 } else { 0 });
        let mut seen = Vec::new();
        risks.retain(|r| {
            !seen.contains(r) && {
                seen.push(*r);
                true
            }
        });
        (!risks.is_empty()).then_some(Found {
            risks,
            title,
            says: Vec::new(),
            habit: None,
            to: Vec::new(),
            sale: false,
        })
    }
}
