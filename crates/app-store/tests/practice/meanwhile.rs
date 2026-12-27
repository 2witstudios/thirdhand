//! Somebody else works on the same version while a plan is carried out: what they did stays, whenever they did it.

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use app_store::wire::{Request, Sent, Wire};
use asc::api::Fake;
use asc::api::store::{OURS, Thing};
use serde_json::{Value, json};

use crate::bench::{Desk, FAST, apple, png, secret, turn};
use crate::client::{Client, once};
use crate::submitting::copy;

/// Does something right before one request, and remembers which request that was.
struct At<'a> {
    fake: &'a Fake,
    left: Cell<u32>,
    then: &'a dyn Fn(&Fake),
    was: Cell<String>,
    /// Where the tool keeps what it replaces. Something in it means that the plan is made and agreed to.
    keeps: PathBuf,
    planned: Cell<bool>,
    /// Whether it happens before every request.
    each: bool,
}

impl Wire for At<'_> {
    fn send(&self, request: &Request) -> Sent {
        if self.each || self.left.get() == 0 {
            (self.then)(self.fake);
            self.planned.set(fs::read_dir(&self.keeps).is_ok_and(|mut d| d.next().is_some()));
            self.was.set(format!("{} {}", request.method, request.url));
        }
        self.left.set(self.left.get().wrapping_sub(1));
        self.fake.send(request)
    }
}

/// `fill` with something that happens before the request of this number. Gives that request, whether the plan was made by
/// then, and what was said. Nothing when there were fewer.
fn fill(desk: &Desk, fake: &Fake, at: u32, then: &dyn Fn(&Fake)) -> Option<(String, bool, String)> {
    filled(desk, fake, at, then, false)
}

/// `fill` with something that is tried before every request.
pub(crate) fn each(desk: &Desk, fake: &Fake, then: &dyn Fn(&Fake)) -> String {
    filled(desk, fake, 0, then, true).unwrap().2
}

fn filled(
    desk: &Desk,
    fake: &Fake,
    at: u32,
    then: &dyn Fn(&Fake),
    each: bool,
) -> Option<(String, bool, String)> {
    let (keeps, left) = (desk.keeps(), Cell::new(at));
    let wire = At { fake, left, then, was: Cell::default(), keeps, planned: Cell::default(), each };
    let outside = app_store::Outside {
        env: &secret,
        wire: Some(&wire),
        pace: FAST,
        now: &|| 1_000_000_000,
        person: None,
        hidden: app_store::secrets::Secrets::default(),
        programs: app_store::programs::Programs::only_from(desk.dir.clone()),
        keeps: Some(desk.keeps()),
        page: None,
    };
    let args = ["fill".to_owned(), desk.dir.join("brief.toml").display().to_string()];
    let mut said = String::new();
    app_store::run(&args, &outside, &mut |line| said += &format!("{line}\n"));
    let was = wire.was.take();
    (!was.is_empty()).then(|| (was, wire.planned.get(), said))
}

fn words(fake: &Fake) -> Thing {
    let store = fake.store.borrow();
    let version = store.all("appStoreVersions").find(|v| v.text("versionString") == "1.1").unwrap();
    store
        .under(&version.id, "appStoreVersionLocalizations")
        .into_iter()
        .find(|w| w.text("locale") == "en-US")
        .unwrap()
}

/// Every part differs, in several requests. Before each request in turn somebody types a text that was to be replaced,
/// or empties it. Only what comes right before the write itself, after the last look, can't be seen by anybody.
#[test]
fn what_is_typed_before_a_write_stays() {
    let old = Desk::new();
    let before = apple();
    old.run("fill", &before).ends(0, "");
    let changed = || {
        let desk = Desk::new().with("Notes keeps what you write.", "Notes keeps it all.");
        desk.with("Schreib es auf", "Schreib alles auf")
            .with("\"eins.png\", \"two.png\"", "\"two.png\", \"eins.png\"")
    };
    for typed in [json!("Typed meanwhile."), Value::Null] {
        let (text, mut after) = (typed.as_str().unwrap_or(""), 0);
        for at in (0..).filter(|at| turn(*at as usize, 2)) {
            let (desk, fake) = (changed(), copy(&before));
            let id = words(&fake).id;
            let then = |fake: &Fake| {
                let mut store = fake.store.borrow_mut();
                let words = store.find("appStoreVersionLocalizations", &id).unwrap();
                words.attributes.insert("description".to_owned(), typed.clone());
            };
            let Some((request, planned, said)) = fill(&desk, &fake, at, &then) else { break };
            let itself = request.starts_with("PATCH ") && request.ends_with(&id);
            if planned {
                after += 1;
                assert!(words(&fake).text("description") == text || itself, "{at} {request}\n{said}");
            } else {
                // Typed before the plan was made, it is part of the plan, and kept. Or the plan just missed it.
                let kept = crate::bench::kept(&desk.keeps());
                let stays =
                    kept.iter().any(|l| l["was"] == typed) || words(&fake).text("description") == text;
                assert!(typed.is_null() || stays, "{at} {request}\n{said}");
            }
        }
        assert!(after > 10, "{after}");
    }
}

/// The same with pictures, taken out or put in another order.
#[test]
fn what_is_done_to_pictures_before_a_write_stays() {
    let old = Desk::new();
    let before = apple();
    old.run("fill", &before).ends(0, "");
    let ours = |fake: &Fake| -> Vec<String> {
        let of = words(fake).id;
        let store = fake.store.borrow();
        let all =
            store.all("appAssetLibraryPlacements").filter(|p| p.app == OURS && !p.linked("image").is_empty());
        all.filter(|p| p.linked("appStoreVersionLocalization") == of).map(|p| p.id.clone()).collect()
    };
    let first = ours(&before);
    let out = |fake: &Fake| fake.store.borrow_mut().things.retain(|t| t.id != first[1]);
    let order = |fake: &Fake| {
        let mut store = fake.store.borrow_mut();
        let at: Vec<usize> =
            first.iter().filter_map(|id| store.things.iter().position(|t| t.id == *id)).collect();
        if let [one, two] = at[..] {
            store.things.swap(one, two);
        }
    };
    for (n, then) in [&out as &dyn Fn(&Fake), &order].into_iter().enumerate() {
        let mut after = 0;
        for at in (0..).filter(|at| turn(*at as usize, 2)) {
            // A text differs too, so that something is kept.
            let desk = Desk::new().with("Notes keeps what you write.", "Notes keeps it all.");
            let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"one.png\", \"two.png\", \"three.png\"]");
            fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
            let fake = copy(&before);
            let Some((request, planned, said)) = fill(&desk, &fake, at, then) else { break };
            let now = ours(&fake);
            let stays = if n == 0 {
                !now.contains(&first[1]) && now.len() < 3
            } else {
                now.starts_with(&[first[1].clone(), first[0].clone()])
            };
            after += u32::from(planned);
            // Before the plan was made it is part of the plan, and asked about.
            assert!(stays || !planned, "{n} {at} {request}\n{now:?}\n{said}");
        }
        assert!(after > 10, "{after}");
    }
}

/// While the person thinks, a group gets a public link, so that others than its testers would get the build.
#[test]
fn a_group_that_is_opened_meanwhile_gets_nothing() {
    let mut client = Client::new(apple());
    let apple_ = client.apple.clone();
    let mut once = once();
    let told = client.run(&Desk::new(), "fill", &mut |q| {
        for t in apple_.fake().store.borrow_mut().things.iter_mut().filter(|t| t.kind == "betaGroups") {
            t.attributes.insert("publicLinkEnabled".to_owned(), json!(true));
        }
        once(q)
    });
    told.ends(4, "changed TestFlight group Friends");
    assert!(!client.apple.fake().writes().iter().any(|w| w.contains("/v1/betaGroups/")));
}
