//! Which rule of one layer counts for a step: the closest, and of two as close the stricter.

use crate::rules::{Answer, Layer, Rule, What, Where};
use crate::table::{Button, Need};

/// The rule of a layer that counts, of those that live. `named`: only those that name a place.
pub(crate) fn in_layer<'l>(
    layer: &'l Layer,
    need: &Need,
    button: &Button,
    named: bool,
    lives: &dyn Fn(&Rule) -> bool,
) -> Option<&'l Rule> {
    let rule = closest(layer, need, button, named, false, lives);
    if need.what != Some(What::Keep) {
        return rule;
    }
    // Once nobody knew this either: what was said of that holds until something here is said of this, and what was said
    // of this button by its name always does.
    let there = |w: &Where| w.names(&need.spot) || w.is_any(&need.spot);
    let there = |r: &Rule| r.place.as_ref().map_or(!named && r.control.is_none(), there);
    let own = layer.rules.iter().any(|r| r.what == need.what && r.presses(button) && there(r) && lives(r));
    let unknown = Need { what: Some(What::Unclear), ..need.clone() };
    let before = closest(layer, &unknown, button, named, own, lives);
    before.into_iter().chain(rule).max_by_key(|r| r.answer)
}

/// The closest by what it says itself. `by_name`: of those for this button alone.
fn closest<'l>(
    layer: &'l Layer,
    need: &Need,
    button: &Button,
    named: bool,
    by_name: bool,
    lives: &dyn Fn(&Rule) -> bool,
) -> Option<&'l Rule> {
    let strictest = |rules: &'l [Rule], fits: &dyn Fn(&Rule) -> bool| {
        // A rule for a button can leave out what it does: a person can't know what we call it. It says nothing of
        // being in its place.
        let about = |r: &Rule| match r.control {
            Some(_) => need.what.is_some() && (r.what.is_none() || r.what == need.what),
            None => r.what == need.what,
        };
        rules.iter().filter(|r| about(r) && lives(r) && fits(r)).max_by_key(|r| r.answer)
    };
    let at = |r: &Rule, is: &dyn Fn(&Where) -> bool| r.place.as_ref().is_some_and(is);
    // The closest of these: for this very place, for every place, and what holds where there is none. Those that hold
    // on another port, or for a website that can't be told, only add to it: each can be about this one.
    let nearest = |of: &dyn Fn(&Rule) -> bool, none: &dyn Fn() -> Option<&'l Rule>| {
        let own = strictest(&layer.rules, &|r| of(r) && at(r, &|w| w.names(&need.spot)));
        let own = own.or_else(|| strictest(&layer.rules, &|r| of(r) && at(r, &|w| w.is_any(&need.spot))));
        let adds = |w: &Where| w.on_port(&need.spot) || w.may_be(&need.spot);
        let more = strictest(&layer.rules, &|r| of(r) && r.answer != Answer::Allow && at(r, &adds));
        own.or_else(none).into_iter().chain(more).max_by_key(|r| r.answer)
    };
    let everywhere = |r: &Rule| r.control.is_none() && r.place.is_none();
    let level = |r: &Rule| r.place.is_none() || at(r, &|w| w.is_any(&need.spot));
    let wide = || strictest(&layer.rules, &everywhere).or_else(|| strictest(layer.level.rules(), &level));
    let whole = || nearest(&|r| r.control.is_none(), &|| if named { None } else { wide() });
    let whole = if by_name { None } else { whole() };
    let this = nearest(&|r| r.control.is_some() && r.presses(button), &|| None);
    match (this, whole) {
        (Some(_), Some(never)) if never.answer == Answer::Never => Some(never),
        (this, whole) => this.or(whole),
    }
}
