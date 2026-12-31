#!/bin/sh
# Plants one fault after another in the engine's receipts, guard and borrowing, and sees the generated
# lists notice each, or the test that is named after an @, which for `lib` is those inside the engine. A name that begins
# with `server-` is for that crate. Works on copies.
#   ./faults.sh                every fault
#   ./faults.sh old-doubts     that one
#   PART=0/8 ./faults.sh       the first of every eight, and so on up to 7/8
#   ./faults.sh --there        plants none: whether each quotes one place, which takes a second
set -eu
cd "$(dirname "$0")"

# name ~ file in the src of its crate ~ what is there ~ what stands there instead
faults() {
  cat <<'LIST'
shown-confirms ~ receipt.rs ~ let reached = took || ~ let reached = true ||
silence-confirms ~ receipt.rs ~ let took = acted.answer == Answer::Handled || ~ let took = acted.answer != Answer::Shown ||
old-doubts ~ receipt.rs ~ && !old_news ~
another-ticket ~ watch.rs ~ self.0.contains(&what) ~ self.0.contains(&what) || matches!(what, What::Handled(_)) && self.0.iter().any(|w| matches!(w, What::Handled(_)))
nearly-that-text ~ receipt.rs ~ same_text(&n.value, text) ~ n.value.contains(text)
nearly-that-number ~ receipt.rs ~ Some(n) if (n - want).abs() < 1e-6 ~ Some(n) if (n - want).abs() < 40.0
any-tick@three ~ receipt.rs ~ c.role == Role::Radio || *was == Tick::Off ~ true
third-mark-a-failure@three ~ receipt.rs ~ Some(t) if ![t, *was].contains(&Tick::Mixed) ~ Some(_)
unread-mark-a-proof@three ~ receipt.rs ~ c.role != Role::Radio && *was == Tick::On ~ c.role != Role::Radio && *was != Tick::Off
any-option ~ receipt.rs ~ Some(n) if n.value == option.label => ~ Some(n) if n.value == option.label || !n.value.is_empty() =>
any-row@selected_options ~ receipt.rs ~ if now(c).is_some_and(|n| n.selected) ~ if now(c).is_some_and(|n| n.selected || n.role == c.role)
any-cursor ~ receipt.rs ~ if view.focus == Some(c.id) ~ if view.focus.is_some()
any-list ~ receipt.rs ~ if view.options(c.id).next().is_some() => Look::AsAsked ~ if view.get(c.id).is_some() => Look::AsAsked
done-called-undone ~ steps.rs ~ let _ = self.fold();\n        picked ~ let shut = self.fold();\n        let picked = picked?;\n        shut.map(|()| picked)
undone-called-done ~ watch.rs ~ failed("It is disabled.") ~ Receipt::Sent(Reason::new("It is disabled.").done())
wait-for-nothing ~ receipt.rs ~ (at >= began && seen.shows(text)) ~ (at >= began)
yes-for-anything ~ guard.rs ~ yes.is_some_and(|y| y.question.still(&question)) ~ yes.is_some()
yes-for-another-window ~ asking.rs ~ for c in around {\n            // A time ~ for c in around.iter().take(0) {\n            // A time
picks-unjudged ~ risk.rs ~ => pick(app, of, option, view) ~ => pick(app, of, option, view).filter(|_| false)
menus-unjudged ~ risk.rs ~ => item(app, path, view) ~ => item(app, path, view).filter(|_| false)
open-is-milder ~ reach.rs ~ if content || runs { vec![Thing::Opened(c.clone())] } else { press(c, view) } ~ if content || runs { vec![Thing::Opened(c.clone())] } else { Vec::new() }
space-is-milder ~ reach.rs ~ Cursor::In(c) => by_key(c, view),\n        _ ~ Cursor::In(_) => Vec::new(),\n        _
default-unjudged ~ reach.rs ~ => all.extend(press(d, view)), ~ => all.extend(press(d, view).into_iter().take(0)),
choices-uncommitted ~ choosing.rs ~ || !known && !waits(c, view) ~ || !known && !waits(c, view) && false
no-end ~ run.rs ~ if self.watch.now() >= end || !hopes && ( ~ if !hopes && (
marks-pass ~ text.rs ~ c == '<' && opens_mark(&s[at + 1..]) ~ c == '<' && at == 0 && opens_mark(&s[at + 1..])
list-left-open ~ steps.rs ~ if let Some(of) = self.unfolded.clone() { ~ if let Some(of) = self.unfolded.clone().filter(|_| self.at > 90) {
any-change-confirms ~ receipt.rs ~ shows_elsewhere(acted) && took && changed ~ shows_elsewhere(acted) && changed
nothing-changed ~ receipt.rs ~ shows_elsewhere(acted) && took && changed ~ shows_elsewhere(acted) && took
fields-not-read-again ~ filled.rs ~ if !action.commits() || ~ if true || !action.commits() ||
risk-ignored ~ guard.rs ~ .filter(|_| !looks) ~ .filter(|_| looks)
place-not-asked ~ table.rs ~ std::iter::once(None).chain(deed.whats.iter().copied().map(Some)) ~ deed.whats.iter().copied().map(Some)
never-is-nothing ~ table.rs ~ if answer > all.answer { ~ if answer > all.answer && answer != Answer::Never {
kept-whatever-is-filled-in ~ rules.rs ~ .any(|b| b == all) ~ .next().is_some()
kept-from-another-window ~ deed.rs ~ .filter(|h| h.chars().count() <= LONGEST) ~ .map(|_| String::new())
job-for-the-risky ~ deed.rs ~ Some(_) => (button(&deed.button.exactly), None), ~ Some(_) => (button(&deed.button.exactly), button(&deed.button.exactly)),
no-is-yes ~ guard.rs ~ said => Err(handing::no(&question, said)), ~ _ => Ok(Yes { question, said: Said::Once }),
passwords-typed ~ forbidden.rs ~ Thing::Picked { of: c, .. } if secret(c) ~ Thing::Picked { of: c, .. } if secret(c) && c.label.is_empty()
no-name-no-risk ~ using.rs ~ if any || !legible(self.c) || ~ if any && !legible(self.c) ||
unknown-runs ~ using.rs ~ (self.named.is_empty() && !known).then_some(Risk::Unclear) ~ (self.named.len() > 99).then_some(Risk::Unclear)
sums-kept ~ deed.rs ~ n.what == Some(What::Pay)); ~ n.what == Some(What::Pay) && ruling.open.len() > 99);
not-judged-in-front ~ watch.rs ~ if !now.alike(&seen) { ~ if false && !now.alike(&seen) {
front-kept ~ watch.rs ~ self.watch.hands.give_back();\n        // A second ~ // A second
front-kept-long ~ watch.rs ~ self.began + self.watch.limits.in_front() ~ self.began + LONGEST_CALL
stale-report-counts ~ watch.rs ~ |f: Front| f.since > began && f.app ~ |f: Front| f.app
person-typing ~ front.rs ~ _ => (idle < still).then_some(BUSY) ~ _ => (idle < Duration::ZERO).then_some(BUSY)
lines-pass ~ text.rs ~ .replace(BREAKS, "⏎") ~ .replace(&BREAKS[..1], "⏎")
no-called-failed ~ run.rs ~ yes.map_err(|no| Receipt::Refused(Reason::new(no).seeing(seen))) ~ yes.map_err(|no| Receipt::Failed(Reason::new(no).seeing(seen)))
rule-called-failed ~ run.rs ~ Receipt::Refused(Reason::new(self.table.refuse(self.at, no))) ~ Receipt::Failed(Reason::new(self.table.refuse(self.at, no)))
failed-called-refused ~ steps.rs ~ Err(failed(DISABLED)) } else { Ok(c) } ~ Err(Receipt::Refused(crate::receipt::Reason::new(DISABLED))) } else { Ok(c) }
sent-as-if-undone ~ receipt.rs ~ Receipt::Sent(Reason::new(said).done()) ~ Receipt::Sent(Reason::new(said))
failed-as-if-undone ~ receipt.rs ~ return Receipt::Failed(Reason::new(words).done()), ~ return Receipt::Failed(Reason::new(words)),
wrong-control ~ find.rs ~ [one] => Ok(one), ~ [one] => Ok(view.controls.iter().find(|c| c.id != one.id && c.role == one.role).unwrap_or(one)),
done-twice ~ run.rs ~ let acted = self.carry_out(make)?; ~ self.carry_out(make)?;\n        let acted = self.carry_out(make)?;
front-always-confirmed ~ receipt.rs ~ there.then_some ~ (there || at.0 > std::time::Duration::ZERO).then_some
breaks-off ~ steps.rs ~ let began = self.watch.now();\n        let end = began + limit; ~ assert!(self.at != 3);\n        let began = self.watch.now();\n        let end = began + limit;
late-app-stays ~ record.rs ~ if ours.came { SETTLES } else { WAKES } ~ if ours.came { SETTLES } else { SETTLES }
key-goes-on ~ clicks.rs ~ if went && self.app.running { ~ if went && false {
key-untold ~ clicks.rs ~ .filter_map(line).collect() ~ .filter(|(_, what)| *what != What::KeyWent).filter_map(line).collect()
key-unheard-in-front ~ watch.rs ~ if matches!(permit.action(), Action::Fold(_)) { self.check() ~ if matches!(permit.action(), Action::Fold(_)) || permit.paused().is_some() { self.check()
key-confirms ~ receipt.rs ~ "The app took it, and the window changed.", false ~ "The app took it, and the window changed.", true
key-chooses@keys_went ~ receipt.rs ~ return proves(words, !matches!(acted.action, Action::Pick { .. })); ~ return proves(words, true);
key-of-the-last-call@keys_went ~ clicks.rs ~ let went = self.key.is_some() || ~ let went = self.key.is_some() || false &&
key-told-elsewhere@keys_went ~ clicks.rs ~ let went = self.key.is_some() || ~ let went = false ||
key-told-by-another@keys_went ~ clicks.rs ~ .extend(self.watch.key.map( ~ .extend(None::<crate::hands::Moment>.map(
key-before-the-steps@keys_went ~ clicks.rs ~ step.unwrap_or(0) ~ step.unwrap_or(receipts.len())
key-asked-about ~ run.rs ~ -> Result<Yes, Receipt> {\n        self.watch.go_on()?; ~ -> Result<Yes, Receipt> {
list-shut-in-front@keys_lists ~ front.rs ~ (self.stays_in_front || unsaid || found) && !matches!(action, Action::Fold(_)) ~ (self.stays_in_front || unsaid || found)
list-in-front-unheard@keys_lists ~ front.rs ~ !lend || matches!(action, Action::Unfold(_)) ~ !lend
late-list-forgotten@shut ~ steps.rs ~ if shown.is_err() && opened { ~ if shown.is_err() && opened && false {
list-comes-again@shut ~ steps.rs ~ self.opened.values().filter( ~ self.opened.values().take(0).filter(
loading-list-forgotten@shut_late ~ steps.rs ~ self.unshown = late.as_ref().map(|of| of.id); ~ self.unshown = None;
late-option-not-waited-for@shut_late ~ steps.rs ~ let late = self.unshown == Some(of.id) && ~ let late = false &&
late-list-lost-by-a-click@shut_late ~ steps.rs ~ self.unfolded.take().filter(|of| self.unshown == Some(of.id)) ~ self.unfolded.take().filter(|_| false)
menu-of-a-page-shut@shut_late ~ steps.rs ~ of.in_page() || of.role != Role::Popup ~ of.role != Role::Popup
menu-of-an-app-shut@shut_late ~ steps.rs ~ of.in_page() || of.role != Role::Popup ~ of.in_page()
menu-told-to-be-a-list@shut_late ~ steps.rs ~ !self.told.controls.iter().any(|c| c.role.acts() ~ !self.told.controls.iter().take(0).any(|c| c.role.acts()
list-of-a-page-not-told@shut_late ~ steps.rs ~ self.more.push((self.at, LISTS[1])); ~ 
their-open-list-taken@shut_late ~ steps.rs ~ self.opened.contains_key(of) || ~ true ||
silent-list-not-told@shut_late ~ steps.rs ~ let unsure = |of: &Control| late(of) || ~ let unsure = |of: &Control| 
list-opened-again-for-nothing@shut_late ~ run.rs ~ self.unfolded.clone().filter(|of| self.unshown != Some(of.id)); ~ self.unfolded.clone();
loading-list-takes-a-key@shut_late ~ steps.rs ~ let mut unsure = self.unshown == Some(of.id) || ~ let mut unsure = 
late-list-not-closed-again@shut_late ~ steps.rs ~ let mut unsure = self.unshown == Some(of.id) || self.watch.unfolding.unsure(of.id); ~ let mut unsure = self.unshown == Some(of.id);
list-not-yet-open-taken-for-closed@shut_late ~ steps.rs ~ let late = |of: &Control| self.unshown == Some(of.id) || self.watch.unfolding.unsure(of.id); ~ let late = |of: &Control| self.unshown == Some(of.id);
late-list-never-sure@shut_late ~ unfolding.rs ~ *id != of.id || !(*said || heard.said(What::Handled(*asked))) ~ *id != of.id || !(*said || heard.said(What::Handled(*asked))) || true
asked-is-as-good-as-opened@shut_late ~ unfolding.rs ~ matches!(done, Ok(Answer::Handled)) ~ matches!(done, Ok(Answer::Handled | Answer::Shown))
list-opened-without-an-answer@shut_late ~ unfolding.rs ~ matches!(done, Ok(Answer::Handled)), done.is_err()) ~ matches!(done, Ok(Answer::Handled)), false)
list-shut-without-an-answer@shut_late ~ steps.rs ~ self.watch.unfolding.closes(of.id); ~ let _ = of;
list-told-without-its-control@shut_late ~ steps.rs ~ unsure(of) && there(of) ~ unsure(of) && (there(of) || true)
seen-list-still-unsure@shut_late ~ unfolding.rs ~ self.unseen.retain(|of, _| view.options(*of).next().is_none()); ~ let _ = view;
loading-list-lost-behind-another@shut_late ~ run.rs ~ self.unshown.filter(|of| self.seen.options(*of).next().is_none()) ~ self.unshown.filter(|_| self.seen.controls.iter().all(|c| c.of.is_none()))
open-list-not-told@shut ~ steps.rs ~ self.more.extend(steps); ~ 
asked-and-not-noted ~ watch.rs ~ is_none_or(late) ~ is_none()
key-cut-for-length@keys_went ~ report.rs ~ clicks.iter().for_each( ~ clicks.iter().filter(|_| size <= RECEIPTS).for_each(
key-pushed-out@keys_went ~ clicks.rs ~ self.all().extend(theirs ~ self.all().clear();\n        self.all().extend(theirs
key-for-nobody@keys_went ~ clicks.rs ~ if (call.cancelled)() { ~ if false {
key-after-a-list@keys_lists ~ steps.rs ~ std::mem::take(&mut self.grabbed).then( ~ false.then(
menu-read-all-the-same@keys_went ~ watch.rs ~ self.patiently(end, true, ~ self.patiently(end, false,
never-asked-to-come@keys_went ~ watch.rs ~ if why.words == LATE); ~ if !why.words.is_empty());
grabs-at-once@keys_lists ~ watch.rs ~ seen.as_read(&mut permit); ~ seen.as_read(&mut permit);\n        permit.pause(self.now());
kept-goes-on ~ clicks.rs ~ b.back == Back::Kept ~ b.back == Back::Kept && false
slow-in-front@front ~ watch.rs ~ matches!(why, Trouble::Hung) { ~ matches!(why, Trouble::Hung) && false {
reason-lost@slow ~ receipt.rs ~ Trouble::Cannot(why) => failed(format!("It can't be read: {}.", why.trim_end_matches('.'))), ~ Trouble::Cannot(_) => failed(HANGS),
stop-unheard@openings ~ opening.rs ~ if let Some(why) = halt() {\n                return Err(why ~ if let Some(why) = halt().filter(|_| false) {\n                return Err(why
cursor-in-front-unjudged@cursor ~ front.rs ~ view.aim(&mut action); ~
cursor-forgotten@cursor ~ front.rs ~ on_cursor(&action).then(|| self.cursor.set(view.focus)); ~
cursor-kept-too-long@cursor ~ run.rs ~ (self.cursor, self.table.chord) = (Cell::default(), None); ~ self.table.chord = None;
key-on-another-website@cursor ~ front.rs ~ self.on.as_ref().is_none_or(on) && ~ (self.on.as_ref().is_none_or(on) || true) &&
cursor-taken-for-the-page@cursor ~ run.rs ~ Some(_) => ELSEWHERE, ~ Some(_) => MOVED,
window-taken-for-a-place-to-write@text_keys ~ reach.rs ~ !c.role.acts() || c.role == Role::Image) ~ c.role == Role::Image)
first-answer-taken-for-the-last@text_keys ~ watch.rs ~ (now.focus.is_none() || blind(&cursor(&now))) ~ now.focus.is_none()
return-in-a-window-by-its-name@text_keys ~ reach.rs ~ c.role.writes() || c.role.acts() && !chord.commands() ~ !chord.commands()
return-by-the-default-button-alone@text_keys ~ reach.rs ~ if !matches!(at, Cursor::In(c) if c.role.writes() ~ if *at != Cursor::Nowhere && !matches!(at, Cursor::In(c) if c.role.writes()
text-keys-kept-too-long@text_keys ~ run.rs ~ (self.cursor, self.table.chord) = (Cell::default(), None); ~ self.cursor = Cell::default();
text-key-by-the-name-beside-it@text_keys ~ steps.rs ~ self.table.chord = Some(chord.clone()); ~
menu-key-where-nobody-says@text_keys ~ forbidden.rs ~ if puts && blind(&cursor(view)) ~ if puts && blind(&cursor(view)) && matches!(action, Action::Start(_))
text-key-asked-about-too-soon@cursor ~ risk.rs ~ Thing::Written(Cursor::Nowhere) => None, ~ 
password-emptied@text_keys ~ forbidden.rs ~ Thing::Removed(all) if all.iter().any(secret) ~ Thing::Removed(all) if all.len() > 99
return-in-a-messenger-unclear@text_keys ~ risk.rs ~ let risks = vec![Risk::Send, Risk::Unread]; ~ let risks = vec![Risk::Unread];
return-not-called-unread@unread ~ risk.rs ~ None => Found::new(Risk::Unread, ~ None => Found::new(Risk::Unclear,
page-behind-the-window@text_keys ~ done_on.rs ~ .filter(|c| inside(c)) ~ 
page-behind-a-frame@text_keys ~ done_on.rs ~ c.in_page() || c.role.acts(); ~ c.in_page() || !matches!(c.role, Role::Window | Role::Dialog);
return-pastes-unseen@text_keys ~ forbidden.rs ~ blind(at) || returns && *at == Cursor::Nowhere ~ blind(at)
text-key-taken-for-return@text_keys ~ forbidden.rs ~ Action::Keys(chord, _) if !chord.puts() ~ Action::Keys(..)
text-put-where-nobody-says@text_keys ~ forbidden.rs ~ blind(at) || returns && *at == Cursor::Nowhere ~ returns
page-behind-the-window-for-a-menu@text_keys ~ done_on.rs ~ Cursor::In(c) if inside(&c) => ~ Cursor::In(c) =>
text-taken-out-where-nobody-says@text_keys ~ chord.rs ~ "backspace" | "delete" | "v" | "x" | "y" ~ "v" | "y"
front-for-what-needs-no-cursor@cursor ~ front.rs ~ on_cursor(action) && self.cursor ~ self.cursor
pasted-from-behind@cursor ~ front.rs ~ self.stays_in_front || unsaid || found ~ self.stays_in_front || found
cursor-untold-called-large@cursor ~ watch.rs ~ late = UNTOLD; ~
pasted-where-nobody-says@cursor ~ watch.rs ~ now.recall(Some(Id(u64::MAX))); ~
pasted-before-it-says@cursor ~ watch.rs ~ if soon + takes * 2 + NOTICE < end { ~ if false {
front-taken-for-a-key-that-may-not-go@text_keys ~ front.rs ~ let pastes = !matches!(action, Action::Keys(..)) && ~ let pastes =
cursor-tried-from-behind@cursor ~ front.rs ~ self.stays_in_front || unsaid || found ~ self.stays_in_front || unsaid
cursor-recalled-over-what-is-said@cursor ~ seen.rs ~ self.view.focus.or(cursor) ~ cursor.or(self.view.focus)
loading-not-waited-for ~ run.rs ~ if self.told.loading {\n                calm = ~ if self.told.loading && false {\n                calm =
renamed-into-risky@renamed ~ find.rs ~ uncounted(now) || risky()) ~ uncounted(now))
renamed-from-risky@renamed ~ find.rs ~ [heard, now].iter().any(|name| ~ [now].iter().any(|name|
renamed-within-the-kind@renamed ~ find.rs ~ .any(|name| !risks(name).is_empty()) ~ .any(|_| risks(heard) != risks(now))
renamed-into-nothing@renamed ~ find.rs ~ now.trim().is_empty() || ~ false ||
renamed-harmless-too@renamed ~ find.rs ~ let other = heard != now && ( ~ let other = heard != now || (
renamed-risky-count@renamed ~ find.rs ~ let other = heard != now && ~ let other = uncounted(heard) != uncounted(now) &&
renamed-row@renamed ~ find.rs ~ matches!(c.role, Role::Row | Role::Option ~ matches!(c.role, Role::Option
renamed-option@renamed ~ find.rs ~ Role::Row | Role::Option | Role::Link ~ Role::Row | Role::Link
renamed-link@renamed ~ find.rs ~ Role::Option | Role::Link | Role::Tab ~ Role::Option | Role::Tab
renamed-tab@renamed ~ find.rs ~ Role::Link | Role::Tab); ~ Role::Link);
renamed-box@renamed ~ find.rs ~ let picked = c.tick.is_some() || ~ let picked =
renamed-count@renamed ~ find.rs ~ picked && uncounted(heard) != uncounted(now) ~ picked
renamed-any-brackets@renamed ~ find.rs ~ n.parse::<u64>().is_ok() ~ !n.is_empty()
renamed-row-by-its-content@renamed ~ find.rs ~ c.role == Role::Row && c.label.is_empty() ~ false
renamed-as-last-seen@renamed ~ find.rs ~ k.looks = looks; ~ k.heard.values_mut().for_each(|h| h.clone_from(&looks.1));\n            k.looks = looks;
renamed-though-not-told@renamed ~ find.rs ~ let told = lines.contains(harmless(&self.line(c)).as_str()); ~ let told = true;
renamed-by-the-apps-words@renamed ~ find.rs ~ let told = lines.contains(harmless(&self.line(c)).as_str()); ~ let told = answer.contains(harmless(&self.line(c)).as_str());
renamed-for-ever@renamed ~ engine.rs ~ refs.borrow_mut().tells(&run.told, &text) ~ ()
loading-said-twice@shut ~ run.rs ~ times(&self.told, t) > times(was, t) ~ times(was, t) == 0
loading-for-ever ~ run.rs ~ (calm + appear).min(began + open) ~ (calm + appear).max(began)
loaded-and-given-up ~ run.rs ~ (calm + appear).min(began + open) ~ (calm.max(began)).min(began + open)
similar-is-taken ~ find.rs ~ plain(&c.label) == want).collect() ~ plain(&c.label).starts_with(&want)).collect()
one-of-two ~ find.rs ~ [one] => Ok(one), ~ [one, ..] => Ok(one),
renamed-as-another-was-told@renamed ~ find.rs ~ refs.agent = table.agent(Ticket(0)); ~ refs.agent = 0;
renamed-though-another-was-told@renamed ~ find.rs ~ .or((!all.is_empty()).then_some("")) ~ 
renamed-though-cancelled@renamed ~ engine.rs ~ (!(call.cancelled)()).then(|| refs.tells( ~ true.then(|| refs.tells(
renamed-though-steps-cancelled@renamed ~ engine.rs ~ (!(call.cancelled)()).then(|| refs.borrow_mut() ~ true.then(|| refs.borrow_mut()
renamed-as-the-front-is-lent@renamed ~ front.rs ~  || self.refs.borrow().another(&self.target, view) ~ 
renamed-by-a-long-text@renamed ~ whole.rs ~ "| "; ~ "";
astray-untold@astray ~ clicks.rs ~ what.to_tell().is_some()) ~ what.to_tell().is_some() && *what != What::KeyAstray)
close-is-harmless@astray ~ risk.rs ~ || !CLOSES.has(&spaced(&readable(last))) ~ || true
close-by-its-whole-name@astray ~ risk.rs ~ CLOSES.has(&spaced(&readable(last))) ~ CLOSES.names(last)
undo-of-closing-asked@astray ~ risk.rs ~ && (undoes\n            || !CLOSES ~ && (!CLOSES
first-with-alt@first ~ first.rs ~ c.ctrl && !c.alt ~ c.ctrl
first-with-both@first ~ first.rs ~ c.cmd != c.ctrl ~ (c.cmd || c.ctrl)
first-prints-shifted@first ~ first.rs ~ "p" | "n" => !c.shift ~ "p" | "n" => true
first-finds-in-mail@first ~ first.rs ~ !c.shift && kind != Kind::Messenger ~ !c.shift
first-opens-in-mail@first ~ first.rs ~ !c.shift && !picky ~ !c.shift
first-any-key@first ~ first.rs ~ _ => false,\n    };\n    let closes ~ _ => true,\n    };\n    let closes
first-by-the-menu-of-its-key@first ~ first.rs ~ pressed(table, action), action) { ~ pressed(table, action).filter(|_| matches!(action, Action::Keys(..))), action) {
first-in-edit@first ~ first.rs ~ [&EDITS, &FORMATS ~ [&FORMATS, &FORMATS
first-in-format@first ~ first.rs ~ &EDITS, &FORMATS, ~ &EDITS,
first-on-the-selection@first ~ first.rs ~ &FORMATS, &TOUCHES] ~ &FORMATS]
insert-not-in-every-language@lib ~ known.rs ~ inserisci, ~ 
first-closes@first ~ first.rs ~ || closes(p) ~ 
first-undoes@first ~ first.rs ~ || undo(p) ~ 
first-unread@first ~ first.rs ~ told(p) && !refused(p) ~ !refused(p)
first-by-its-last-name@first ~ first.rs ~ item.path.iter().all(|p| ~ [last].iter().all(|p|
first-in-mail-like-anywhere@first ~ first.rs ~ (!picky || ~ (true ||
first-never-new-in-mail@first ~ first.rs ~ || MAKES.names(last)) ~ )
first-by-the-last-look@first ~ run.rs ~ table.shown = Refs::of(refs, table).began(&told, &seen); ~ Refs::of(refs, table).began(&told, &seen); table.shown = Some(watch.now());
first-shown-to-another@first ~ find.rs ~ self.shown.get(&self.agent).copied() ~ self.shown.values().next().copied()
first-never-shown@first ~ find.rs ~ self.shown.insert(self.agent, view.at); ~ 
save-of-theirs-unasked@first ~ first.rs ~ if !table.strange.get() || ~ if true ||
save-of-theirs-always-asked@first ~ find.rs ~ any(|c| !used(c)) ~ any(|c| used(c) || !used(c))
save-of-theirs-used-by-another@first ~ find.rs ~ (self.agent, w.id))) ~ (0, w.id)))
save-of-theirs-with-always@first ~ first.rs ~ habit: None, sale ~ sale
save-of-theirs-passes-change@first ~ deed.rs ~ [Risk::Marked | Risk::Ruled] ~ [Risk::Marked]
any-of-theirs-asked@first ~ first.rs ~ if saves(p) || ~ if true ||
save-of-theirs-by-its-name@first ~ first.rs ~ is_some_and(|c| c.is("s") && command(c)) ~ is_some_and(|_| false)
save-of-theirs-as-a-draft@first ~ first.rs ~ is_some_and(|l| drafts(l)) ~ is_some_and(|_| false)
save-of-theirs-in-front@first ~ front.rs ~ self.table.strange.set(self.refs.borrow().strange(view)); ~ 
save-of-theirs-in-any-window@first ~ find.rs ~ { view.around(c.id) } else ~ { let _ = c; &view.controls[..1] } else
save-of-theirs-called-by-the-first@first ~ says.rs ~ Cursor::In(c) => Some(c.id), ~ Cursor::In(_) => None,
first-where-it-was-used@first ~ first.rs ~ table.strange.get() && beside( ~ beside(
beside-only-where-unused@first ~ guard.rs ~ let beside = first::beside( ~ let beside = first::may(
ref-for-any-new-one@generated ~ find.rs ~ gone.get(l).filter(|_| new) ~ gone.values().next().filter(|_| new)
ref-whatever-is-beside-it@renamed ~ find.rs ~ [beside(i.checked_sub(1)), beside(Some(i + 1))] ~ [String::new(), String::new()]
two-are-waited-for@generated ~ find.rs ~ seeing(all), may_come: false ~ seeing(all), may_come: true
window-lent-over-ours@own_window ~ front.rs ~ _ if front.window != Window::Theirs => ~ _ if false && front.window != Window::Theirs =>
window-back-unseen@own_window ~ watch.rs ~ f.window == Window::Theirs }, until) ~ f.window == Window::Theirs || true }, until)
window-asked-is-there@own_window ~ receipt.rs ~ && person.front.window != Window::Asked; ~ ;
window-never-came@own_window ~ watch.rs ~ is_none_or(|a| a == app) && front.window != Window::Asked; ~ is_none_or(|a| a == app);
window-outlives-the-app@own_window ~ record.rs ~ if known {\n            self.front.window ~ if false {\n            self.front.window
asked-forgotten-by-the-next@woke ~ record.rs ~ if o.behind { o.asked } else { o.until } ~ None
asked-forgotten-by-the-second@woke ~ record.rs ~ if o.behind { o.asked } else { o.until } ~ o.until.filter(|_| !o.behind)
asked-for-longer-each-time@woke ~ record.rs ~ if o.behind { o.asked } else { o.until } ~ if o.behind { Some(until) } else { o.until }
asked-though-it-answered-since@woke ~ record.rs ~ if ours.behind { &mut ours.asked } else { &mut ours.until } ~ if ours.behind { continue } else { &mut ours.until }
asked-without-an-end@woke ~ record.rs ~ ours.asked.is_none_or(|t| at > t) ~ ours.asked.is_none()
stirred-like-asked@woke ~ record.rs ~ until: Some(until), behind: true, asked } ~ until: Some(until), behind: asked.is_none(), asked }
report-is-never-late@front ~ record.rs ~ SETTLES: Duration = Duration::from_millis(750) ~ SETTLES: Duration = Duration::from_millis(500)
asked-comes-only-once@front ~ record.rs ~ if !ours.came && ours.behind { ~ if !ours.came {
end-told-twice@record ~ record.rs ~ .or(self.ended); ~ ;
open-list-cant-be-told@shut ~ steps.rs ~ options(of.id).next().is_some() || unsure(of) ~ options(of.id).next().is_some()
nobody-is-one-agent@agents ~ table.rs ~ agent.is_none().then_some(ticket) ~ agent.is_none().then_some(0)
agents-by-their-name@agents ~ table.rs ~ let agent = self.caller.agent.as_ref(); ~ let agent = Some(&self.caller.name);
agents-by-their-job@agents ~ table.rs ~ let agent = self.caller.agent.as_ref(); ~ let agent = self.caller.job.as_ref();
window-back-because-missed@own_window ~ record.rs ~ Window::Theirs } else { Window::Asked }; ~ Window::Theirs } else { Window::Theirs };
window-known-though-missed@own_window ~ record.rs ~ if known {\n            self.front.window ~ if true {\n            self.front.window
window-from-before-the-question@own_window ~ record.rs ~ window: self.front.window, ..under } ~ ..under }
their-list-shut@shut ~ unfolding.rs ~ (Action::Unfold(of), Ok(_) | Err(Trouble::Hung)) => ~ (Action::Unfold(of), _) =>
connection-looks-like-an-agent@agents ~ table.rs ~ let agent = self.caller.agent.as_ref(); ~ let agent = self.caller.agent.as_ref().map(|a| format!("{a:?}").contains('1'));
twin-in-front@front ~ front.rs ~ named(&self.target, v).len() ~ named(&self.target, v).len().min(1)
gone-window-told@endings ~ report.rs ~ if why.words == GONE) { ~ if why.words == GONE) && false {
twin-of-a-key@cursor ~ front.rs ~ let by_name = !matches!(action, Action::Keys(..) | Action::Menu(_)); ~ let by_name = !matches!(action, Action::Menu(_));
twin-of-a-menu-item@cursor ~ front.rs ~ let by_name = !matches!(action, Action::Keys(..) | Action::Menu(_)); ~ let by_name = !matches!(action, Action::Keys(..));
twin-of-what-a-ref-means@front ~ front.rs ~ named(&self.target, v).len() ~ action.control().map(|c| named(&c.label, v).len())
only-one-list-told@shut ~ steps.rs ~ in open { ~ in open.into_iter().take(1) {
list-loads-again@shut ~ steps.rs ~ for closed in [false, true] { ~ for closed in [true] {
list-loaded-before@shut ~ engine.rs ~ .filter(|_| run.opened.is_empty()) ~ 
bar-by-a-claim-that-knows-no-window@bars ~ claims/bar.rs ~ Bar { here: open.clone(), ..Bar::default() } ~ { let _ = open; Bar::default() }
last-seen-told-as-now@endings ~ engine.rs ~ let unseen = run.finish(was.as_ref().unwrap_or(&first)).err(); ~ let unseen = run.finish(was.as_ref().unwrap_or(&first)).err().filter(|r| matches!(r, Receipt::Failed(why) if why.words.contains("running")));
option-pastes-unseen@text_keys ~ reach.rs ~ Thing::Used(c) | Thing::Command { option: c, .. } => ~ Thing::Used(c) =>
option-pastes-before-anyone-says@text_keys ~ done_on.rs ~ Action::Pick { of, option } => of.role == Role::MenuButton && pastes(&option.label), ~ 
held-not-counted@held ~ held.rs ~ if more.is_empty() || ~ if true || 
held-only-in-one-call@held ~ run.rs ~ refs.borrow_mut().held.begins(); ~ refs.borrow_mut().held = Default::default();
held-also-by-the-person@held_seen ~ run.rs ~ refs.borrow_mut().held.begins(); ~
held-only-when-on@held_leaks ~ held.rs ~ { c.tick.map(|_| Tick::On) } ~ { c.tick }
held-without-its-heading@held ~ held.rs ~ at.and_then(|at| about(&view.controls, at)) ~ at.and(None)
held-though-taken-back@held_leaks ~ held.rs ~ let was = take(&mut self.all, |h| h.c.id == c.id && alike(&h.c, c)); ~ let was = None;
held-though-off-again@held ~ held.rs ~ if c.role == Role::Radio { c.tick } else ~ if false { c.tick } else
held-for-what-refuses@held ~ held.rs ~ answers(&c.label) != Some(Answers::Refuses) && ~ 
held-by-the-name-alone@held ~ held.rs ~ != Some(Answers::Refuses) && (harms || settles(&c.label)), ~ != Some(Answers::Refuses) && harms,
held-and-out-of-sight-untold@held ~ asking.rs ~ distinct(unseen(case).filter(|h| !told(h.c.id)).map(|h| h.said.clone())) ~ Vec::new()
held-for-ever@held_seen ~ held.rs ~ .for_each(|h| h.over = true) ~ .for_each(drop)
held-ended-though-unseen@held_seen ~ held.rs ~ { ends && gone(c) } ~ { ends && there(c).is_empty() }
held-ended-by-one-of-two@held_seen ~ held.rs ~ { ends && gone(c) } ~ { ends }
held-not-when-drawn-anew@held_seen ~ held.rs ~ (h.c.id, h.over) = (c.id, false); ~ h.over = false;
held-not-when-back@held_seen ~ held.rs ~ (h.c.id, h.over) = (c.id, false); ~ h.c.id = c.id;
held-ended-by-next@held_seen ~ held.rs ~ && !turns(l); ~ ;
held-by-its-number-alone@held_seen ~ held.rs ~ h.c.id == c.id && alike(&h.c, c) ~ h.c.id == c.id
keep-as-unknown@keep ~ risk.rs ~ Risk::Keep => What::Keep, ~ Risk::Keep => What::Unclear,
keep-every-name@keep ~ using.rs ~ && !known) ~ && !keeps(self.c))
keep-an-item@keep ~ using.rs ~ && self.c.role == Role::Button && !self.more ~ && !self.more
keep-with-a-value@keep ~ using.rs ~ && !self.more; ~ ;
keep-without-changes@keep ~ using.rs ~ [&SAVES, &SAVES_CHANGES, &CREATES] ~ [&SAVES, &CREATES]
keep-in-an-app@keep ~ using.rs ~ c.in_page() && (named(&c.label) ~ (named(&c.label)
keep-without-create@keep ~ using.rs ~ [&SAVES, &SAVES_CHANGES, &CREATES] ~ [&SAVES, &SAVES_CHANGES]
keep-among-many@keep ~ using.rs ~ found.extend(all.iter().any(keeps).then_some(Risk::Keep)); ~
keep-not-by-opening@keep ~ choosing.rs ~ found.extend(keeps(c).then_some(Risk::Keep)); ~
keep-not-by-a-row@keep ~ choosing.rs ~ found.extend((!found.is_empty() && keeps(c)).then_some(Risk::Keep)); ~
keep-lifts-nothing@keep ~ in_layer.rs ~ named, lifts, lives); ~ named, None, lives);
keep-lifts-all@keep_rules ~ in_layer.rs ~ .filter_map(near).max(); ~ .filter_map(near).max().map(|_| Near::Here);
keep-lifts-a-port@keep_rules ~ in_layer.rs ~ &|r| here && of(r) && r.answer != Answer::Allow ~ &|r| lifts.is_none() && of(r) && r.answer != Answer::Allow
keep-button-lifts-a-never@keep_rules ~ in_layer.rs ~ && r.control.is_none() && lives(r); ~ && r.presses(button) && lives(r);
keep-button-lifts-in-tables@table ~ in_layer.rs ~ && r.control.is_none() && lives(r); ~ && r.presses(button) && lives(r);
keep-over-a-button@keep ~ in_layer.rs ~ before.into_iter().chain(rule) ~ before.filter(|_| lifts.is_none()).into_iter().chain(rule)
keep-of-another-time@keep ~ in_layer.rs ~ && r.control.is_none() && lives(r); ~ && r.control.is_none();
keep-all-is-said@keep ~ guard.rs ~ open(What::Keep) && open(What::Unclear) ~ false
keep-not-by-key@keep ~ risk.rs ~ page.map(|c| c.place.clone()).unwrap_or_default() ~ Default::default()
keep-told-first@keep ~ found.rs ~ Risk::Marked | Risk::Keep | ~ Risk::Marked |
keep-what-was-said-before@keep ~ in_layer.rs ~ if need.what != Some(What::Keep) { ~ if true {
keep-by-the-unknown-alone@keep ~ in_layer.rs ~ before.into_iter().chain(rule) ~ before.into_iter()
keep-without-a-job@keep ~ deed.rs ~ Some(What::Unclear | What::Keep) => ~ Some(What::Unclear) =>
keep-as-two-things@set ~ deed.rs ~ need.what == Some(What::Keep) && keeps(n) ~ false
keep-one-yes-for-half@table ~ table.rs ~ (r.what == need.what || both) ~ r.what == need.what
keep-both-for-any-button@table ~ table.rs ~ && r.what == Some(What::Keep) && r.control.is_some() ~ && r.what == Some(What::Keep)
keep-in-another-frame@keep ~ choosing.rs ~ && b.place == c.place ~
later-asked-all-the-same@later ~ guard.rs ~ Answer::Ask if waits(&found) => ~ Answer::Ask if waits(&found) && false =>
later-where-it-is-kept@later ~ guard.rs ~ table.kept.get() || ~
later-over-a-rule@later ~ guard.rs ~ || table.asks_for(&deed) ~
later-by-any-rule@later ~ table.rs ~ r.answer == Answer::Ask && named(r) ~ r.answer == Answer::Ask
later-with-no-question@later ~ held.rs ~ risks.extend(waits.as_ref().map(|_| Risk::Unclear)); ~
later-also-a-deed@later ~ later.rs ~ !deed() && found ~ found
later-also-what-costs@later ~ later.rs ~ && *r != Risk::Pay ~
later-also-at-once@later ~ later.rs ~ at_once(&said(scope(app, view, Some(c)))) || ~
later-also-warned-of@later_told ~ later.rs ~ || warns(&said(dialog)) ~
later-without-a-no@later ~ later.rs ~ (refuses && !commits.is_empty()) ~ (!commits.is_empty())
later-without-a-button@later ~ later.rs ~ (refuses && !commits.is_empty()) ~ (refuses)
later-by-any-button@later ~ later.rs ~ .filter(|l| settles(l) || one(l)) ~ .filter(|l| !l.is_empty())
later-by-a-link@later ~ later.rs ~ b.role == Role::Button && b.place ~ b.role.acts() && b.place
later-in-another-frame@later ~ later.rs ~ && b.place == c.place ~
later-in-no-dialog@later ~ later.rs ~ view.dialog(c.id)?.first() ~ view.around(c.id).first()
later-though-saved@later ~ later.rs ~ SAVED.names(t) || ~
later-though-it-says-saved@later ~ later.rs ~ || KEPT.has(&spaced(&readable(t))) ~
later-by-a-button-called-saved@later ~ later.rs ~ !c.role.acts() && (says( ~ (says(
later-kept-forgotten@later ~ held.rs ~ self.kept = distinct(std::mem::take(&mut self.kept)); ~ self.kept = now.controls.iter().filter(|c| keeps(c)).map(|c| page(&c.place)).collect();
later-though-it-did-more@later ~ held.rs ~ self.kept.push(page(&c.place)); ~
later-never-over@later ~ held.rs ~ || with(h)) ~ )
later-over-by-itself@later ~ held.rs ~ !picks(c) && (over ~ (over
later-instructs-never@later_told_what ~ instructs.rs ~ let asks = ~ let asks = |_: &str| false; let _ =
later-instructs-by-its-first@later_told_what ~ instructs.rs ~ if CHOOSE.contains(first) && between.iter().all(|word| OF_ACCESS.is(word)) ~ if CHOOSE.contains(first)
later-instructs-any-first@later_told_what ~ instructs.rs ~ if CHOOSE.contains(first) && between ~ if between
later-instructs-short@later_told_what ~ instructs.rs ~ || chooses(t) && words(t).contains(" access ") ~
later-instructs-with-others@later_told_what ~ instructs.rs ~ !told && parts ~ (!told || true) && parts
later-unread@later_told_what ~ later.rs ~ || close::unread(view, dialog, c) ~
later-language-is-a-yes@later_told_what ~ instructs.rs ~ && !language(c, view) ~
later-instructs-beside-more@later_told_what ~ instructs.rs ~ .all(|one| excused(one) || ~ .any(|one| excused(one) ||
later-soon@later_told_what ~ instructs.rs ~ SOON.has(&words(t)) || ~
later-details-no-question@later_told_what ~ instructs.rs ~ one.trim_end().ends_with('?') && ~
later-details-seen@later_told_what ~ instructs.rs ~ && !SEEN.has(&rest) ~
later-details-another-deed@later_told_what ~ instructs.rs ~ !risks(&rest).is_empty() || ~
later-details-binds@later_told_what ~ instructs.rs ~ || names::binds(&rest); ~ ;
later-no-rows@later_told_what ~ later.rs ~ matches!(c.role, Role::Row | Role::Option) && c.of.is_none() => ~ matches!(c.role, Role::Row | Role::Option) && false =>
later-row-says-yes@later_told_what ~ later.rs ~ !(row && answering(c, view) || warned) ~ !warned
later-row-with-a-price@later_told_what ~ later.rs ~ || !amounts(name).is_empty(); ~ ;
later-row-both-chosen@later_told_what ~ held.rs ~ (h.c, h.said, h.risks) = ~ let _ =
later-row-gone-is-over@later_told_what ~ held.rs ~ |c| !picks(c) && over(&c.label) && gone(c) ~ |c| over(&c.label) && gone(c)
option-asked-as-a-button@later_told_what ~ risk.rs ~ if c.role == Role::Option && waits ~ if false && waits
option-by-itself-anywhere@later_told_what ~ risk.rs ~ if c.role == Role::Option && waits(app, c, view) => ~ if c.role == Role::Option =>
option-long-is-content@later_told_what ~ choosing.rs ~ if c.role == Role::Row && !blank ~ if !blank
menu-item-is-an-option@later_told_what ~ later.rs ~ matches!(c.role, Role::Row | Role::Option) && c.of ~ matches!(c.role, Role::Row | Role::Option | Role::MenuItem) && c.of
later-language-beside-a-no@later_told_what ~ instructs.rs ~ list().all(|o| code(&o.label)) && ~
later-language-alone@later_told_what ~ instructs.rs ~ && list().any(|o| o.id != c.id && o.label.contains('-')) ~
later-only-the-button-known@later ~ held.rs ~ || !(came || turns(&c.label) || harmless(&c.label)) ~
later-lost-unread@later_lost ~ held.rs ~ self.all.extend(own.clone()); ~
later-lost-with-its-page@later_lost ~ held.rs ~ (h.dialog, h.over) = (Some(dialog), false); ~ h.dialog = Some(dialog);
later-dialog-drawn-anew@later_lost ~ held.rs ~ (h.dialog, h.over) = (Some(dialog), false); ~ h.over &= dialog.label.is_empty() && false;
later-said-of-what-failed@later_lost ~ report.rs ~ if !matches!(receipt, Some(Receipt::Failed(r)) if !r.done) { ~ {
later-unsaid-of-what-was-done@later_lost ~ report.rs ~ Some(Receipt::Failed(r)) if !r.done) ~ Some(Receipt::Failed(_)))
later-file-for-a-page-untold@file_window_held ~ held.rs ~ (any || untold ~ (any && false || untold
later-back-by-any-dialog@later_lost ~ held.rs ~ .filter(|_| open || !blank(&d.label)) ~
later-lost-by-another-name@later_lost ~ held.rs ~ && (left || refused || !h.open()) ~
later-lost-if-turned@later_lost ~ held.rs ~ let held = Held { c, said, risks, shows: true, over: false, dialog, waits }.after(was); ~ let (held, _) = (Held { c, said, risks, shows: true, over: false, dialog, waits }, was);
later-lost-by-another-double-click@later_lost ~ held.rs ~ ends && c.in_page() ~ false
later-ends-by-every-click@later_lost ~ held.rs ~ ends && c.in_page() ~ c.in_page()
later-ends-by-no-open@later_lost ~ held.rs ~ matches!(action, Action::Open(_)) || matches! ~ matches!
later-ends-by-no-return@later_lost ~ held.rs ~ || matches!(action, Action::Keys(k, _) if k.key == "return") ~
later-ends-by-no-option-of-a-list@later_lost ~ held.rs ~ | Thing::Picked { option: c, .. } if picks(c) ~ if picks(c)
later-lost-by-a-double-click@later_lost ~ held.rs ~ Thing::Opened(c) => harms && c.in_page(), ~
later-lost-by-a-tab@later_lost ~ held.rs ~ Thing::Chosen(c) => settles(&c.label), ~
later-asked-before-it-is-done@later_lost ~ held.rs ~ self.asked = permit.asked().to_vec(); ~ self.asked = permit.asked().to_vec(); self.done();
later-lost-from-behind@later_lost ~ front.rs ~ self.refs.borrow_mut().held.acts(&self.watch.app, &permit, &self.seen, self.at);\n        if !lend { ~ if !lend {
later-lost-in-front@later_lost ~ front.rs ~ self.refs.borrow_mut().held.acts(&app, &permit, view, self.at); ~
later-on-a-page-untold@later_lost ~ held.rs ~ maybe || here ~ here
later-page-untold-by-the-button@later_lost ~ held.rs ~ (any || untold(&page) || here.iter().any(untold)) ~ untold(&page)
later-page-untold-by-the-choice@later_lost ~ held.rs ~ (any || untold(&page) || here.iter().any(untold)) ~ here.iter().any(untold)
later-details-by-others@later_told_what ~ instructs.rs ~ && !THEIRS.has(&rest) ~
later-over-with-another-dialog@later_told ~ held.rs ~ !(came || turns ~ !(turns
later-over-with-its-page@later ~ held.rs ~ !(came || turns(&c.label) || ~ !(came ||
later-warned-of-around-it@later_told ~ later.rs ~ warns(&said(dialog)) ~ warns(&said(scope(app, view, Some(c))))
later-warning-untold@file_window_held ~ held.rs ~ says: distinct(found.says.into_iter().chain(warns)), ~
later-by-each-invite@later_told ~ later.rs ~ .count() == 1; ~ .count() > 0;
later-not-by-invite@later_told ~ later.rs ~ settles(l) || one(l)) ~ settles(l))
later-an-address-is-a-deed@later_told ~ later.rs ~ && !DETAILS.names(name) ~
yes-to-a-frame-shows-its-name@websites ~ engine.rs ~ asked = filter.filter(|name| page.is_called(name)).map(|_| page); ~ asked = None;
yes-to-a-frame-goes-by-its-site@websites ~ told.rs ~ || c.place.pages().contains(page)) ~ || c.place.sites().contains(&page.sites()[0]))
question-speaks-of-one-part@websites ~ guard.rs ~ let of = around.filter(|_| !matches!(site, Site::Host(_))); ~ let of = around.filter(|_| false);
frame-gone-is-not-said@websites ~ told.rs ~ (!self.controls.is_empty()).then_some(()); ~ Some(());
own-page-looked-for-in-itself@websites ~ told.rs ~ retain(|c| page.pages().len() == 1 || c.place ~ retain(|c| c.place
page-dropped-by-its-new-name@places ~ view.rs ~ .filter(|c| c.depth == 0 || !others || !within(c)).cloned().map(at) ~ .cloned().map(at).filter(|c| c.depth == 0 || !others || !within(c))
later-kinds-untold@later_told ~ held.rs ~ if kinds.is_empty() { said } ~ if true { said }
later-not-named@later_told ~ held.rs ~ open: open.iter().map(|h| (h.c.id, h.told(view))).collect(), ~
later-named-twice@later_told ~ asking.rs ~ c.selected == selected && !told(c.id) ~ c.selected == selected
later-gone-named-twice@later ~ asking.rs ~ .filter(|h| !told(h.c.id)) ~
later-asked-is-open@later_told ~ held.rs ~ .for_each(|w| w.asked = true); ~ .for_each(|w| w.asked = false);
later-open-untold@later_told ~ held.rs ~ Some(_) => ONLY_CHOSEN, ~ Some(_) => "",
later-kept-is-not-said@later_told ~ held.rs ~ Some(h) if self.kept.contains(&page(&h.c.place)) => KEEPS, ~
later-of-an-earlier-call@later_told ~ held.rs ~ .for_each(|w| w.step = 0); ~ .for_each(drop);
later-of-any-step@later_told ~ held.rs ~ |w| w.step == step) ~ |_| true)
later-dropped-is-open@later_told ~ held.rs ~ !self.over && self.waits ~ self.waits
file-with-what-is-open@file_window_held ~ held.rs ~ if found.is_some_and(|f| f.given.is_some()) {\n        return true; ~ if found.is_some_and(Found::gives_files) {\n        return false;
file-with-what-was-asked@file_window_held ~ held.rs ~ && (!files || h.open()) ~
file-open-on-a-page-untold@file_window_held ~ held.rs ~ maybe || here ~ here
file-open-is-read-with-it@file_window_held ~ asking.rs ~ {first}{}{}", part((OPEN, open)), ~ {first}{}{}", "",
file-always-with-what-is-open@file_window_held ~ asking.rs ~ found.open.first().map(|_| NEVER_ASKED) ~ None
file-sum-of-its-path@file_window_held ~ held.rs ~ sale: found.gives_files(), ~ sale: false,
file-called-like-a-refusal@file_window ~ own.rs ~ c.id == w.open || c.role != Role::Button || ~ c.id == w.open ||
window-named-is-the-first@which_window ~ says.rs ~ all.iter().position(|c| c.id == id)); ~ all.iter().position(|c| c.id == id)).map(|_| 1);
window-named-though-it-may-be-another@which_window ~ says.rs ~ names.all(|name| name == first) ~ true
window-named-is-the-other@which_window ~ says.rs ~ return around.last().unwrap_or_default(); ~ if let Some(its) = around.last() { return its; } return all.iter().filter(own).map(name).last().unwrap_or_default();
window-named-by-its-page@which_window ~ says.rs ~  && !drawn(c); ~ ;
window-named-without-its-dialog@which_window ~ says.rs ~ matches!(c.role, Role::Window | Role::Dialog) && !drawn ~ matches!(c.role, Role::Window) && !drawn
window-unnamed-beside-a-menu@which_window ~ says.rs ~ filter(|c| c.depth == 0).filter(own) ~ filter(|c| c.depth == 0)
browser-tab-told@drafts ~ draft.rs ~ (window.contains(&plainly(&c.label)) || !with(c)) ~ !with(c)
browser-tab-untold-though-it-says-more@which_window ~ draft.rs ~ (window.contains(&plainly(&c.label)) || !with(c)) ~ true
browser-tab-of-another-window@which_window ~ draft.rs ~  || !with(c)) ~ )
browser-tab-untold-beside-a-menu@which_window ~ draft.rs ~ is_none_or(|all| beside(all) || has(all, c.id)) ~ is_none_or(|all| has(all, c.id))
file-row-is-an-address@file_window_asks ~ reach.rs ~  || view.file_windows.iter().any(|w| w.holds(c, view)) ~ 
file-window-told-whole@file_window_asks ~ draft.rs ~ files.is_none_or(|w| w.chosen(c, view)) ~ true
file-window-without-what-is-chosen@file_window_asks ~ handing.rs ~ c.selected && in_list(c) && self.holds(c, view) ~ false
file-window-though-the-cursor-is-elsewhere@file_window_asks ~ handing.rs ~ known && on.iter().all(|c| w.holds(c, view)) ~ known
file-window-though-the-cursor-is-unknown@file_window_asks ~ handing.rs ~ (Action::Keys(..), _) => return None, ~ 
file-window-tells-the-sums-of-the-page@file_window_asks ~ draft.rs ~ !found.sale && files.is_none() ~ !found.sale
file-row-clicked-unasked@file_window_asks ~ risk.rs ~ c.role == Role::Row && view.file_windows ~ false && view.file_windows
file-window-tells-the-files@file_window_asks ~ asking.rs ~ files_from.is_none() && amounts(t) ~ amounts(t)
withheld-is-used@file_window_withheld ~ guard.rs ~ no.or_else(|| withheld(app, action, view, table)) ~ no.or_else(|| withheld(app, action, view, table).filter(|_| false))
withheld-window-told-to-all@file_window_withheld ~ handing.rs ~ if names_pages(app, table) { why } else { NOT_NOW } ~ if names_pages(app, table) || true { why } else { NOT_NOW }
withheld-window-stays-open@file_window_withheld ~ handing.rs ~ chord.key == "escape" && !chord.commands()) ~ chord.key == "none" && !chord.commands())
withheld-without-a-list@file_window_withheld ~ handing.rs ~ let (_, why) = view.withheld.iter().find(|(id, _)| *id == c.id)?; ~ let why = view.withheld.iter().find(|(id, _)| *id == c.id).map_or("", |(_, why)| *why);
unknown-key-opens-nothing@file_window_withheld ~ chord.rs ~ _ if self.shift => None, ~ _ if self.shift => Some(Stays::Moves),
held-in-its-frame-alone@held_seen ~ held.rs ~ place.pages().into_iter().next() ~ place.pages().into_iter().last()
held-not-from-a-button-with-a-list@held_seen ~ held.rs ~ | Thing::Command { .. } => true, ~ => true,
held-though-done-at-once@held_seen ~ held.rs ~ c.role != Role::MenuButton || ~ true ||
held-though-it-shows@held_seen ~ held.rs ~ own.clone().filter(|_| !shows) ~ own.clone()
held-as-it-was-called@held_seen ~ held.rs ~ Some(c) => [self.risks.clone(), kinds(c, view)].concat(), ~ Some(_) => self.risks.clone(),
held-after-leaving@held_seen ~ held.rs ~ !unread(c) && if left { ~ !unread(c) && if false && left {
held-after-leaving-if-away@held_leaks ~ held.rs ~ if left { other } ~ if left { gone(c) }
held-ended-by-an-address@held_leaks ~ held.rs ~ if left { other } ~ if left { there(c).is_empty() }
held-ended-by-a-blank-page@held_leaks ~ held.rs ~ now.controls.iter().any(Control::in_page) && ~ 
held-not-for-a-save-as-a-pop-up@held_leaks ~ held.rs ~ settles(&c.label) || harms && ~ harms &&
held-lost-if-another-turned@held_leaks ~ held.rs ~ shows |= its(c).is_some(); ~ shows |= own.as_ref().is_some_and(|o| o.c.role == c.role);
held-as-the-list-says-alone@held_leaks ~ held.rs ~ its(c).map_or(Vec::new(), |o| o.risks.clone()) ~ Vec::new()
held-as-it-was-left@held_leaks ~ held.rs ~ if self.shows && (c.tick, &c.value) ~ if false && (c.tick, &c.value)
held-not-for-a-save-with-a-list@held_leaks ~ held.rs ~ || harms && !harmless(&c.label) ~ 
held-not-for-a-save-on-a-list@held_leaks ~ held.rs ~ harms || settles(&of.label) || settles(&option.label) ~ harms || settles(&of.label)
held-not-for-the-list-of-a-save@held_leaks ~ held.rs ~ harms || settles(&of.label) || settles(&option.label) ~ harms || settles(&option.label)
held-not-for-a-long-list@held_leaks ~ held.rs ~ all.iter().any(|c| c.role == Role::Option && settles(&c.label)) ~ false && all.is_empty()
held-not-for-a-key@held_seen ~ held.rs ~ || c.role.unfolds() ~ 
held-not-for-rows@held_seen ~ held.rs ~ c.in_page() && c.role == Role::Row ~ false
held-not-for-options@held_seen ~ held.rs ~ chooses(c) || matches!(c.role, Role::Option | Role::Row) ~ chooses(c)
held-not-for-the-menu@held_seen ~ held.rs ~ Thing::Item(path) => harms || saves(path) ~ Thing::Item(_) => harms
files-pasted@pasted ~ clipboard.rs ~ if holds == Holds::Plain { ~ if holds != Holds::Unknown {
untold-pasted@pasted ~ clipboard.rs ~ if holds == Holds::Plain { ~ if holds != Holds::Files {
pasted-where-nobody-looks@pasted ~ clipboard.rs ~ clipboard.unwrap_or_default().holds ~ clipboard.map_or(Holds::Plain, |c| c.holds)
paste-by-a-kept-yes@pasted ~ clipboard.rs ~ habit: None, given, ..found ~ habit: None, given: given.filter(|_| false), ..found
paste-by-another-letter@pasted ~ clipboard.rs ~ (c.is("v") || !c.key.is_ascii()) ~ c.is("v")
paste-by-its-key-alone@pasted ~ clipboard.rs ~ let sure = by_key || reach(app, action, view).iter().any(by_name); ~ let sure = by_key; let _ = by_name;
paste-by-its-name-alone@pasted ~ clipboard.rs ~ let sure = by_key || ~ let sure = by_key && false ||
paste-for-all-in-its-step@pasted ~ clipboard.rs ~ .filter(|_| matches!(action, Action::Keys(..) | Action::Menu(_))) ~ .filter(|_| true)
paste-in-an-unknown-language@pasted ~ clipboard.rs ~ && table.beside_paste; ~ && false;
paste-only-into-browsers@pasted ~ clipboard.rs ~ app.kind == Kind::Browser || view ~ app.kind == Kind::Browser && view
paste-where-no-page-is@pasted ~ clipboard.rs ~ (may && page(app, view)).then ~ may.then
paste-in-what-was-not-read@pasted ~ clipboard.rs ~ .is_empty() || unread() ~ .is_empty() || unread() && false
clipboard-not-compared@pasted ~ clipboard.rs ~ if self.hands.clipboard() != clipboard => Err ~ if self.hands.clipboard() != clipboard && false => Err
clipboard-changed-unsaid@pasted ~ clipboard.rs ~ sure: true }) if hands.clipboard() != clipboard ~ sure: true }) if hands.clipboard() != clipboard && false
copied-by-itself-called-pasted@pasted ~ clipboard.rs ~ sure: true }) if ~ .. }) if
paste-into-a-missing-page@pasted_unseen ~ clipboard.rs ~ shows || !view.pageless.is_empty() || ~ shows ||
paste-into-a-page-that-comes-in-front@pasted_unseen ~ front.rs ~ self.table.pastes.set(look(hands, self.table, &app, &action, view)); ~ let _ = hands;
a-yes-for-any-clipboard@pasted ~ asking.rs ~ clipboard.map(|what| (what, view.focus)) ~ clipboard.map(|_| view.focus)
undrawn-in-browsers-alone@undrawn_apps ~ done_on.rs ~ own_or_untold) || into()) ~ own_or_untold) || into() && false)
covered-costs-the-others@undrawn_apps ~ lacks.rs ~ || why == Some(COVERED) && !around.is_empty(); ~ || why == Some(COVERED) && false;
held-not-for-return@held ~ held.rs ~ Thing::Sent(..) | Thing::Hidden(_) => true, ~ Thing::Sent(..) => false,
undrawn-people-are-asked@undrawn ~ told.rs ~ self.undrawn().is_none() || self ~ true || self
undrawn-reloads@undrawn ~ done_on.rs ~ (undrawn(action, view).is_some() || !things.iter().all(reloads)) ~ !things.iter().all(reloads)
undrawn-step-on-it@undrawn ~ done_on.rs ~ undrawn(action, view).filter(|_| missing) ~ undrawn(action, view).filter(|_| false)
undrawn-not-found-says-why@undrawn ~ run.rs ~ Receipt::from(m).because(self.seen.undrawn()) ~ Receipt::from(m)
undrawn-wait-says-why@undrawn ~ steps.rs ~ .because(self.seen.undrawn()) ~
undrawn-beside-a-file-window@file_window_beside ~ done_on.rs ~ any(paged) || asked() { ~ any(paged) || false && asked() {
undrawn-untold-pages-are-one@lib ~ done_on.rs ~ known(page) && view ~ view
undrawn-page-gets-a-file@file_window_beside ~ done_on.rs ~ window.page.iter().any(told)); ~ window.page.is_some());
undrawn-other-file-windows-page@lib ~ handing.rs ~ w.page.is_some() && dialog.iter().any(|o| o.id == w.open); ~ w.page.is_some();
undrawn-another-windows-page@undrawn ~ told.rs ~ self.undrawn().is_none() || self.controls.iter().any(|c| c.place == *page) ~ self.undrawn().is_none()
undrawn-receipt-after-it-went@undrawn ~ run.rs ~ .because(lost) ~
undrawn-going-proves-a-press@undrawn ~ run.rs ~ changed_by_it && lost.is_none() ~ changed_by_it
undrawn-any-window-ends-a-choice@undrawn ~ held.rs ~ now.lacks(window) ~ now.undrawn().is_some()
undrawn-quitting-counts-one@minimised ~ done_on.rs ~ view.undrawn().is_some() && everywhere(action, view) ~ false && everywhere(action, view)
undrawn-dialog-about-quitting@minimised ~ lacks.rs ~ && !alone && !every ~ && !alone
undrawn-minimised-counts-everywhere@minimised ~ lacks.rs ~ let apart = minimised(why) || ~ let apart =
undrawn-step-without-a-window@minimised ~ done_on.rs ~ !minimised(view.why(window)) ~ true || !minimised(view.why(window))
undrawn-closes-it@undrawn ~ done_on.rs ~ Action::Keys(chord, _) if chord.commands() && chord.key == "w" => !stays, ~ Action::Keys(chord, _) if chord.commands() && chord.key == "w" => true,
undrawn-minimised-and-off-everywhere@minimised ~ lacks.rs ~ [Some(MINIMISED), Some(MINIMISED_AND_OFF)] ~ [Some(MINIMISED)]
undrawn-front-with-the-display-off@minimised ~ lacks.rs ~ MINIMISED => "Begin ~ MINIMISED | MINIMISED_AND_OFF => "Begin
undrawn-new-tab-where-none-helps@undrawn ~ lacks.rs ~ other.as_deref().unwrap_or(way) ~ None.unwrap_or(way)
undrawn-look-names-no-other@undrawn ~ lacks.rs ~ self.instead.map(|other| ~ None::<&str>.map(|other|
undrawn-front-for-a-covered-page@undrawn_apps ~ lacks.rs ~ COVERED => "A piece of its window has to be in sight, and the person can move what lies over it", ~ COVERED => "Begin with a `front` step to have it there",
undrawn-windows-know-one-reason@minimised ~ done_on.rs ~ !minimised(view.why(window)) ~ view.why(window) != Some(crate::MINIMISED)
undrawn-others-know-one-reason@minimised ~ done_on.rs ~ !minimised(Some(*why)) ~ *why != crate::MINIMISED
undrawn-unread-dialog-is-closed@undrawn_later ~ held.rs ~ filter(|d| !unread(d) && now.get(d.id).is_none()) ~ filter(|d| now.get(d.id).is_none())
undrawn-unread-button-is-gone@undrawn_later ~ held.rs ~ && !(unread(c) || commits(c, before) ~ && !(now.partial() || commits(c, before)
undrawn-unread-choice-is-gone@undrawn ~ held.rs ~ !unread(c) && if left ~ if left
undrawn-choice-ends-with-its-window@undrawn ~ held.rs ~ !read || now.lost(c, before); ~ now.lost(c, before);
undrawn-minimised-ends-a-choice@minimised ~ held.rs ~ !read || now.lost(c, before); ~ !read;
put-back-unsaid@used ~ front.rs ~ find(|s| s.put_back) ~ find(|s| s.put_back && s.back == Back::Kept)
server-quits-in-the-middle@quitting ~ work.rs ~ |now| now.running > 0) ~ |_| false)
server-quit-waits-for-the-whole-call@quitting ~ host.rs ~ chat.ended() || self.host.work.ends() ~ chat.ended()
server-begins-as-it-ends@quitting ~ work.rs ~ if now.ends || now.is_closed() ~ if now.is_closed()
server-late-yes-at-the-end@quitting ~ host.rs ~  && !over() ~
server-quit-waits-for-an-answer@quitting ~ host.rs ~ self.patience, &over, ask) ~ self.patience, &|| false, ask)
undrawn-choice-on-another-website@undrawn_later ~ held.rs ~ maybe || here.contains(&page) ~ maybe || true
selected-option-not-told-behind@selected_options ~ draft.rs ~ c.selected && in_list(c) && ~ c.selected && in_list(c) && c.role == Role::Row &&
selected-option-says-nothing-of-it@selected_options ~ asking.rs ~ beside(&|c| c.selected && in_list(c)) ~ beside(&|c| c.selected && c.role == Role::Row)
yes-for-another-selected-option@selected_options ~ asking.rs ~ filter(|c| !known && c.selected && in_list(c)) { ~ filter(|c| !known && c.selected && c.role == Role::Row) {
already-selected-confirms@selected_options ~ receipt.rs ~ already(acted) || acted.doubted ~ acted.doubted
already-on-confirms@selected_options ~ receipt.rs ~ Aim::Selected(_) | Aim::Tick(..)) ~ Aim::Selected(_))
already-selected-waited-for@selected_options ~ receipt.rs ~ !by_word && !already(acted) || ~ !by_word ||
already-selected-not-said@selected_options ~ receipt.rs ~ (Look::AsAsked(_), _) if already(acted) => ~ (Look::AsAsked(_), _) if !already(acted) =>
selected-option-not-seen@selected_options ~ receipt.rs ~ _ if in_list(c) => ~ _ if in_list(c) && c.role == Role::Row =>
selected-option-not-committed@selected_options ~ set.rs ~ matches!(c.role, Role::Tab | Role::Disclosure) ~ matches!(c.role, Role::Tab | Role::Option | Role::Disclosure)
selected-option-done-by-sending@selected_options ~ using.rs ~ (!in_list(o) || self.kind == Kind::Keeps) ~ (!in_list(o) || o.role == Role::Option || self.kind == Kind::Keeps)
option-said-of-another@selected_options ~ says.rs ~ rows || !in_list(t) || ~ rows || t.role != Role::Row ||
ticked-option-not-said@selected_options ~ says.rs ~  || t.role == Role::Option && ticked(t) ~ 
marked-option-is-selected@selected_options ~ set.rs ~ (c.role, Role::Row | Role::Option) && c.of.is_none() ~ (c.role, Role::Row | Role::Option)
sign-of-another-key@landing ~ receipt.rs ~ heard.said(What::Landed(acted.ticket)) ~ (0..99).any(|n| heard.said(What::Landed(Ticket(n))))
password-does-not-stop@landing ~ receipt.rs ~ return Some(Receipt::Sent(Reason::new(words).done().stopping())); ~ return Some(Receipt::Sent(Reason::new(words).done()));
moved-cursor-called-a-website@cursor ~ run.rs ~ _ if on_cursor(&action) && was.is_some() ~ _ if false && was.is_some()
other-field-not-told@landing ~ receipt.rs ~ (field && (sends || key.puts())).then_some ~ (field && !field).then_some
new-page-taken-for-a-move@landing ~ receipt.rs ~ (seen.get(seen.focus?)?, seen.get(at.id)?) ~ (seen.get(seen.focus?)?, ())
new-page-by-the-address-taken-for-a-move@landing ~ receipt.rs ~ now.in_page() && acted.before.get(now.id).is_some(); ~ now.in_page();
withheld-field-named@landing ~ receipt.rs ~ told.get(now.id) ~ seen.get(now.id)
gone-field-not-told@landing ~ receipt.rs ~ (key.is("return") && at.in_page() && ~ (key.is("never") && at.in_page() &&
gone-field-of-any-return@landing ~ receipt.rs ~ && at.in_page() && seen.get(at.id).is_none() ~ && at.in_page()
confirmed-beside-it@landing ~ run.rs ~ changed && beside.is_none() ~ changed
sent-form-forgotten@landing ~ run.rs ~ beside = beside.or_else(|| ~ beside = None::<String>.or_else(||
password-not-told@landing ~ receipt.rs ~ if heard.said(What::InPassword(acted.ticket)) { ~ if false && heard.said(What::InPassword(acted.ticket)) {
late-key-passes@landing ~ landing.rs ~ .count() == 1; ~ .count() > 0;
late-deletion-passes@landing ~ landing.rs ~ let shorter = replaced > 1 || ~ let shorter = replaced > 99 ||
late-key-passes-for-a-deletion@landing ~ landing.rs ~ let shorter = replaced > 1 || matches!(&*key.key, "backspace" | "delete"); ~ let shorter = replaced > 1;
late-letter-over-more-passes@landing ~ landing.rs ~ shorter && o.puts() ~ shorter && matches!(&*o.key, "backspace" | "delete")
late-paste-blocks@landing ~ landing.rs ~ o.puts() && !pastes(o) ~ o.puts() && (!pastes(o) || o.ctrl)
late-letter-v-passes@landing ~ landing.rs ~ o.is("v") && (o.cmd || o.ctrl && !o.alt) ~ o.is("v")
late-key-forgotten@landing ~ landing.rs ~ retain(|other| !only || other != key) ~ retain(|other| other != key)
locked-capitals@landing ~ landing.rs ~ (other.key == key.key || ~ (other == key ||
capital-of-any-letter@landing ~ landing.rs ~ if key.shift && c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase()) ~ if key.shift && c.is_alphabetic() => c.to_uppercase().next()
locked-digits@landing ~ landing.rs ~ (third || !plain(other)) ~ (third || other.shift && !plain(other))
break-at-the-end-cut@landing ~ landing.rs ~ (0..=self.ends) ~ (0..=0)
same-text-is-a-sign@landing ~ landing.rs ~ .filter(|new| *new != self.text) ~ .filter(|_| true)
file-counts-as-saving@file_window_held ~ found.rs ~ given.files.is_some() ~ given.files.is_none()
withheld-for-disabled@file_window_told ~ steps.rs ~ let disabled = !why && ~ let disabled =
open-window-told-to-all@file_window_told ~ giving.rs ~ any(|w| !self.hears(w, of)) ~ any(|w| false && !self.hears(w, of))
window-that-came-told-to-all@file_window_told ~ giving.rs ~ Some(_) => CAME, ~ _ => UNTOLD,
window-that-came-called-none@file_window_told ~ giving.rs ~ Some(_) => CAME, ~ _ => NONE,
goes-on-without-a-window@file_window_choose ~ giving.rs ~ Reason::new(why).done().stopping() ~ Reason::new(why).done()
person-there-told-to-all@file_window_keys ~ steps.rs ~ theirs && self.hears(w, &c) ~ theirs
pressed-after-the-person-was-there@file_window_keys ~ front.rs ~ let permit = self.permit(make, &mut said)?;\n            self.still_behind(&mut lent)?; ~ let permit = self.permit(make, &mut said)?;
chosen-where-the-person-is@file_window_keys ~ giving.rs ~ run.able(run.seen.get(open.id).unwrap_or(open).clone())? ~ run.seen.get(open.id).unwrap_or(open).clone()
disabled-button-asked-about@file_window_choose ~ giving.rs ~ run.able(of.clone())? ~ { let _ = &run; of.clone() }
window-that-never-rests@file_window_keys ~ front.rs ~ is_some_and(|l| self.watch.now() < l.until) ~ is_some()
link-is-another-file@file_window_rows ~ giving.rs ~ if file == path || real == Some(Path::new(file)) ~ if file == path || false && real == Some(Path::new(file))
where-a-link-leads-told@file_window_rows ~ giving.rs ~ failed(self.next(window, open, path)) ~ failed(self.next(window, open, Path::new(path).canonicalize().ok().as_deref().and_then(Path::to_str).unwrap_or(path)))
any-key-where-no-path-goes@file_window_rows ~ giving.rs ~ None => false, ~ None => true,
space-on-the-button-that-opens@file_window_rows ~ giving.rs ~ Some(_) => cursor.is_none_or(lists), ~ Some(_) => true,
menu-where-no-path-goes@file_window_rows ~ giving.rs ~ Action::Menu(_) => page, ~ Action::Menu(_) => true,
double-click-where-no-path-goes@file_window_rows ~ giving.rs ~ any(|o| o.id == window.open)) ~ any(|_| false))
refusal-tells-of-the-window@file_window_rows ~ giving.rs ~ if hears { OPENS } else { NOT_NOW } ~ if hears || true { OPENS } else { NOT_NOW }
look-yes-for-any-website@file_window_rows ~ asking.rs ~ w.open, &w.page).hash ~ w.open).hash
look-yes-after-a-stop@file_window_rows ~ jobs.rs ~ kept.typed.clear(); ~ let _ = &kept.typed;
row-of-another-dialog-only-selects@file_window_rows ~ handing.rs ~ o.id == w.open) ~ o.id != w.open)
another-question-spared-in-the-window@lib ~ handing.rs ~ .all(|need| need.what == Some(What::Upload)) ~ .all(|_| true)
next-is-a-row-without-a-name@file_window_rows ~ giving.rs ~ .filter(|name| !name.is_empty()) ~ .filter(|_| true)
known-files-asked-twice@file_window_once ~ asking.rs ~ let known = found.given.as_ref().is_some_and(|g| g.files.is_some()); ~ let known = false;
new-title-where-no-page-is-told@file_window_once ~ asking.rs ~ else if !found.given.as_ref().is_some_and(handing::Given::is_known) { ~ else if !known {
file-for-a-covered-page-untold@file_window_once ~ done_on.rs ~ let why = undrawn(action, view).filter(|_| missing); ~ let why = undrawn(action, view).filter(|_| missing && view.file_windows.is_empty());
named-by-a-frame@by_words ~ by_words.rs ~ c.place == of.place && ~ 
page-renamed-asks-again@page_renamed ~ asking.rs ~ in_page && like_the_page(c) ~ false && in_page && like_the_page(c)
page-renamed-with-a-sum@page_renamed ~ asking.rs ~ && amounts(&c.label).is_empty() && !carries(&c.label); ~ && !carries(&c.label);
page-renamed-with-a-file@page_renamed ~ asking.rs ~ && amounts(&c.label).is_empty() && !carries(&c.label); ~ && amounts(&c.label).is_empty();
page-renamed-with-an-address@page_renamed ~ asking.rs ~ && amounts(&c.label).is_empty() && !carries(&c.label); ~ && amounts(&c.label).is_empty() && !file(&c.label);
tab-closed-by-another-name@page_renamed ~ asking.rs ~ in_page && used(app, action, view).is_some_and(|c| c.in_page()); ~ in_page && used(app, action, view).is_none_or(|_| true);
app-renamed-like-a-page@page_renamed ~ asking.rs ~ app.kind == Kind::Browser && !lacks ~ app.kind != Kind::Files && !lacks
anything-renamed-like-a-page@page_renamed ~ own.rs ~ c.role == Role::Page || matches!(c.role, Role::Window | Role::Tab) && !c.in_page() ~ c.role == Role::Page || !c.role.writes()
another-tab-is-the-same@page_renamed ~ asking.rs ~ c.tick.map(|t| t as u8), c.selected, ~ c.tick.map(|t| t as u8), c.selected && !renames(c),
window-around-uncounted@page_renamed ~ asking.rs ~ says::title(app, action, view).hash(&mut all); ~ (says::title(app, action, view).len() > 999).hash(&mut all);
memory-of-a-pages-own-tab@page_renamed ~ own.rs ~ self.role == Role::Tab && !self.in_page() ~ self.role == Role::Tab
page-renamed-while-cut@page_renamed ~ asking.rs ~ Kind::Browser && !lacks && ~ Kind::Browser && 
shortcut-as-if-in-the-page@page_renamed ~ asking.rs ~ Action::Keys(..) | Action::Menu(_) => puts(action), ~ Action::Keys(..) | Action::Menu(_) => puts(action) || true,
paste-as-if-the-browsers@page_renamed ~ asking.rs ~ Action::Keys(..) | Action::Menu(_) => puts(action), ~ Action::Keys(..) | Action::Menu(_) => puts(action) && false,
return-as-if-the-browsers@page_renamed ~ asking.rs ~ chord.key == "return" || !chord.commands() => true ~ !chord.commands() => true
page-named-by-whom-it-is-for@page_renamed ~ asking.rs ~ (draft.whom, draft.sums) ~ (draft.whom.len(), draft.sums)
page-named-by-what-a-sum-is-for@page_renamed ~ asking.rs ~ (draft.whom, draft.sums) ~ (draft.whom, draft.sums.len())
memory-of-anything@page_renamed ~ own.rs ~ self.role == Role::Tab && !self.in_page() ~ !self.in_page()
file-swapped-after-the-yes@file_window_together ~ giving.rs ~ is_some_and(|with| !with.is_there(run.table)) ~ is_some_and(|with| false && !with.is_there(run.table))
file-told-by-its-name@file_window_together ~ together.rs ~ table.looked_up(real) == Attaches::File(real.clone(), *number) ~ matches!(table.looked_up(real), Attaches::File(now, _) if now == *real)
file-waits-for-the-disk@file_window_together ~ together.rs ~ told.recv_timeout(SOON).ok()? ~ told.recv().ok()?
file-of-the-persons-own-goes@file_window_together ~ giving.rs ~ Some(w) if w.files == files && run.table.with.as_ref().is_none_or(|with| with.shows(w)) => { ~ Some(_) => {
file-to-another-pages-window@file_window_together ~ giving.rs ~ w.page.as_ref() == Some(&of.place); ~ w.page.as_ref() == Some(&of.place) || true;
file-yes-for-a-second-press@file_window_together ~ giving.rs ~ self.table.with = None; ~ let _ = &self.table.with;
file-window-stays-after-a-failure@file_window_together ~ giving.rs ~ self.cancel(open, first, path); ~ let _ = (first, path);
file-window-said-to-be-closed@file_window_together ~ giving.rs ~ "The window for files is still open." ~ "The window for files is closed."
file-window-of-the-person-closed@file_window_together ~ giving.rs ~ .find(refuses).filter(|_| !chose) ~ .find(refuses).filter(|_| !chose || true)
file-window-closed-where-they-are@file_window_together ~ giving.rs ~ if theirs || self.look(Scope::Visible).is_err() { ~ if theirs && false || self.look(Scope::Visible).is_err() {
file-with-a-deed@file_window_together ~ together.rs ~ let more = begins(&spaced(&readable(name))) || settles(name) || confirms(name); ~ let more = settles(name) || confirms(name);
file-with-a-name-that-sends@file_window_together ~ together.rs ~ risks(name).iter().all(|risk| *risk == Risk::Upload) ~ true
file-always-for-the-button@file_window_together ~ guard.rs ~ Some(_) => Offer { each_time: Some(TWO), ..Offer::default() }, ~ Some(_) => offer(&ruling, &deed, *marked, confirms, lacks),
file-no-says-which@file_window_together ~ giving.rs ~ Receipt::Refused(why.seeing(Vec::new())) ~ Receipt::Refused(why)
file-real-path-in-the-receipt@file_window_together ~ giving.rs ~ said.replace(real, path) ~ said.replace(real, real)
file-never-after-the-press@file_window_together ~ guard.rs ~ .filter(|(_, file)| file.answer == Answer::Never) ~ .filter(|(_, file)| false && file.answer == Answer::Never)
file-folder-rule-by-the-buttons-name@file_window_together ~ together.rs ~ exactly.iter().flat_map(|folder| table.called(folder)).collect(); ~ exactly.iter().flat_map(|folder| table.called(folder)).filter(|_| false).collect();
file-window-closed-by-a-page-button@file_window_together ~ giving.rs ~ its && window.holds(c, &self.seen) && ~ its &&
file-pressed-is-not-said@file_window_together ~ giving.rs ~ format!("{PRESSED} {}", self.became(open)) ~ self.became(open).to_owned()
file-refused-after-the-press-untold@file_window_together ~ receipt.rs ~ Sent(reason) | Refused(reason), Some(why)) ~ Sent(reason), Some(why))
steered-window-told@file_window_steered ~ told.rs ~ if !there || lets || ~ if true || !there || lets ||
steered-window-hidden-for-good@file_window_steered ~ told.rs ~ if !there || lets || ~ if !there ||
steered-window-told-after-a-stop@file_window_steered ~ jobs.rs ~ kept.stops += 1; ~ kept.steered.clear(); kept.stops += 1;
steered-window-looked-through-unasked@file_window_steered ~ handing.rs ~ !leaves && !table.hides(window.open, view) || ~ !leaves ||
steered-window-told-without-its-button@file_window_steered ~ told.rs ~ seen.part(one.panel).or_else(|| ~ None.or_else(||
steered-window-told-while-unlisted@file_window_steered ~ told.rs ~ .filter(|one| one.run == app.run) ~ .filter(|one| one.run == app.run && !seen.file_windows.is_empty())
steered-window-told-after-a-cut-look@file_window_steered ~ told.rs ~ (one.lost || seen.cut); ~ (one.lost || seen.cut) && false;
steered-window-never-gone@file_window_steered ~ told.rs ~ table.notes(one, there); ~ table.notes(one, true);
closing-asks-for-the-front@file_window_steered ~ front.rs ~ if self.table.tidies.is_some() { ~ if self.table.tidies.is_some() && false {
LIST
}

# Each worker has one copy and one build folder, so only the engine is built again.
work() {
  copy=$1; mkdir "$copy"
  git ls-files --cached --others --exclude-standard | while read -r f; do [ ! -f "$f" ] || echo "$f"; done | tar -cf - -T - | tar -xf - -C "$copy"
  cd "$copy"
  # Whatever the caller has set: in a shared folder one worker would test another's fault.
  export CARGO_TARGET_DIR="$copy/target"
  missed=0
  while IFS= read -r line; do
    name=${line%% ~ *} rest=${line#* ~ } test=generated
    case $name in *@*) test=${name#*@} ;; esac
    case $test in lib) in=--lib ;; *) in="--test $test" ;; esac
    case $name in server-*) crate=server ;; *) crate=engine ;; esac
    file=crates/$crate/src/${rest%% ~ *} rest=${rest#* ~ }
    was=${rest% ~*} now=${rest##* ~} now=${now# }
    cp "$file" kept
    WAS=$was NOW=$now perl -0pi -e 'my ($w, $n) = @ENV{qw(WAS NOW)}; s/\\n/\n/g for $w, $n; s/\Q$w\E/$n/ or exit 3' "$file" || { echo "GONE     $name: $file no longer says that"; missed=1; cp kept "$file"; continue; }
    said=$(LISTS=${LISTS:-100000} cargo test --profile proof -q -p $crate $in 2>&1) && ok=1 || ok=0
    printf '%s\n' "$said" > said
    if [ $ok = 0 ] && grep -q 'The shortest list\|HANG\|--- FAILED' said; then
      echo "noticed  $name: $(sed -n 's/^\(HANG: \)\{0,1\}\(seed .*\)/\1\2/p; s/ --- FAILED$//p' said | sort -r | head -1 | cut -c1-110)"
    else
      # A broken fault says nothing about the tests. It is red too.
      if grep -q '^error.*could not compile' said; then echo "BROKEN   $name: it doesn't compile"; else echo "MISSED   $name"; fi
      grep -A6 '^error' said | head -12; missed=1
    fi
    cp kept "$file"
  done
  return $missed
}

# Only the first place is changed, so with a second one the fault may be in the wrong one.
there() {
  faults | perl -e 'while (<STDIN>) {
    chomp; my ($name, $file, $was) = split / ~ /; $was =~ s/ ~$//; $was =~ s/\\n/\n/g; $all++;
    $file = ($name =~ /^server-/ ? "server" : "engine") . "/src/$file";
    if (!exists $text{$file}) { local $/; open(my $in, "<", "crates/$file"); $text{$file} = $in ? <$in> : ""; }
    my $n = () = $text{$file} =~ /\Q$was\E/g;
    if ($n != 1) { print "$name: $file says that $n times, not once\n"; $bad++; }
  } print "$all faults, each in one place\n" unless $bad; exit($bad || !$all ? 1 : 0)'
}

if [ "${1:-}" = --work ]; then work "$2"; exit; fi
if [ "${1:-}" = --there ]; then there; exit; fi
[ $# = 0 ] || PART=
part=${PART:-0/1} of=${PART:-0/1}; part=${part%%/*} of=${of#*/}
case $part$of in *[!0-9]*) of=0 ;; esac
[ -n "$part" ] && [ "${of:-0}" -gt "$part" ] || { echo "PART is like 0/8 up to 7/8" >&2; exit 2; }
# Under its own number: a run that was killed can't take its copies away, and the next one does.
for left in "${TMPDIR:-/tmp}"/thirdhand-faults.*; do kill -0 "${left##*.}" 2>/dev/null || rm -rf "$left"; done
all=${TMPDIR:-/tmp}/thirdhand-faults.$$; mkdir "$all"
# Without its copy a worker stops, and what it was running writes until then.
trap 'rm -rf "$all" || :; wait; rm -rf "$all"' EXIT; trap 'exit 1' HUP INT TERM
if [ $# = 0 ]; then faults | awk -v part="$part" -v of="$of" 'NR % of == part' > "$all/list"; fi
# By its name, with or without the test after the @. One that isn't here must not look like one that was noticed.
for name; do faults | grep -E "^$name(@[a-z_]+)? " >> "$all/list" || { echo "no fault is called $name" >&2; exit 2; }; done
workers=${WORKERS:-4}
i=0; while IFS= read -r line; do printf '%s\n' "$line" >> "$all/part$((i % workers))"; i=$((i + 1)); done < "$all/list"
for part in "$all"/part*; do ./faults.sh --work "$part.copy" < "$part" > "$part.said" 2>&1 || touch "$all/missed" & done
wait
cat "$all"/*.said
noticed=$(cat "$all"/*.said | grep -c '^noticed ' || true) ran=$(wc -l < "$all/list") there=$(faults | wc -l)
echo "$((noticed)) noticed of $((ran)) planted; there are $((there)) in all${PART:+, and this was part $PART}"
[ "$noticed" -eq "$ran" ] || touch "$all/missed"
[ ! -f "$all/missed" ] || { echo "not every fault was noticed" >&2; exit 1; }
