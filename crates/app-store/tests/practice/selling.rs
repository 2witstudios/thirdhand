//! Price, countries and content rights: compared by all, written only by `store`, and only as they were shown.

use serde_json::{Value, json};

use crate::bench::{Desk, Ran, apple};
use crate::secrets::clean;
use asc::api::shop::{COUNTRIES, price, take_out};
use asc::api::store::{NEIGHBOUR, OURS};
use asc::api::{Fake, Fault};

/// A brief that wants another price, one country less and one more, and the content of others.
fn other() -> Desk {
    let desk = Desk::new().with("price = \"0\"", "price = \"4.99\"").with("[\"CHN\"]", "[\"DEU\"]");
    desk.with("third_party_content = false", "third_party_content = true")
}

fn code(ran: &Ran) -> String {
    let line = ran.said.lines().find_map(|l| l.strip_prefix("code    ")).unwrap();
    line.split_whitespace().next().unwrap().to_owned()
}

/// Price and countries, as `app` has them.
fn state(fake: &Fake, app: &str) -> Vec<String> {
    let store = fake.store.borrow();
    let mut all: Vec<String> = Vec::new();
    for t in store.things.iter().filter(|t| t.app == app) {
        match t.kind.as_str() {
            "appPrices" => {
                let point = store.all("appPricePoints").find(|p| p.id == t.linked("appPricePoint")).unwrap();
                all.push(format!("{} {}", t.linked("territory"), point.text("customerPrice")));
            }
            "territoryAvailabilities" if t.attributes["available"] == true => {
                all.push(t.linked("territory").to_owned())
            }
            "apps" => all.push(t.text("contentRightsDeclaration").to_owned()),
            _ => {}
        }
    }
    all.sort();
    all
}

fn after() -> Vec<String> {
    ["CHN", "FRA", "JPN", "USA", "USA 4.99", "USES_THIRD_PARTY_CONTENT"].map(str::to_owned).to_vec()
}

#[test]
fn each_change_is_named_and_made_only_with_its_code() {
    let (desk, fake) = (other(), apple());
    let neighbour = state(&fake, NEIGHBOUR);
    let ran = desk.run("store", &fake).ends(1, "These changes reach people at once");
    for change in [
        "differs price: Apple has \"0.0 in USA\", the brief says \"4.99 in USA, and",
        "differs country DEU: Apple has true, the brief says false",
        "differs country CHN: Apple has false, the brief says true",
        "differs content rights: Apple has \"DOES_NOT_USE",
    ] {
        assert!(ran.said.contains(change), "{change} in {}", ran.said);
    }
    assert_eq!(fake.writes(), Vec::<String>::new());
    let ran = desk.store("00000000", &fake).ends(1, "The code is for other changes");
    assert!(ran.said.contains("reach people at once"), "{}", ran.said);
    assert_eq!(fake.writes(), Vec::<String>::new());
    clean(&desk.store(&code(&ran), &fake).ends(0, "read back from Apple. 4 writes"));
    assert_eq!(state(&fake, OURS), after());
    assert_eq!(state(&fake, NEIGHBOUR), neighbour);
    assert_eq!(*fake.trespasses.borrow(), Vec::<String>::new());
    desk.run("store", &fake).ends(0, "Nothing was changed");
}

#[test]
fn a_code_is_good_for_what_was_shown_and_nothing_else() {
    let (desk, fake) = (other(), apple());
    let ran = desk.run("store", &fake).ends(1, "");
    // Someone else changes a country meanwhile.
    take_out(&mut fake.store.borrow_mut(), OURS, "FRA");
    desk.store(&code(&ran), &fake).ends(1, "differs country FRA");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

#[test]
fn a_change_that_comes_up_halfway_isnt_made() {
    let (desk, fake) = (other(), apple());
    let ran = desk.run("store", &fake);
    fake.fault("PATCH /v1/apps/", 0, 1, Fault::Meanwhile);
    desk.store(&code(&ran), &fake).ends(2, "a change the person hasn't seen: country FRA");
    assert!(!state(&fake, OURS).contains(&"FRA".to_owned()));
}

#[test]
fn fill_and_compare_only_say_what_differs() {
    let (desk, fake) = (other(), apple());
    let before = state(&fake, OURS);
    desk.run("compare", &fake).ends(1, "store   country DEU");
    let ran = desk.run("fill", &fake).ends(1, "4 for app-store store");
    assert!(ran.said.contains("store   price: Apple has"), "{}", ran.said);
    assert_eq!(state(&fake, OURS), before);
    for word in ["appPriceSchedules", "Availabilities", "PATCH /v1/apps/"] {
        assert!(!fake.writes().iter().any(|w| w.contains(word)), "{word}");
    }
}

#[test]
fn a_new_app_gets_all_three() {
    let fake = apple();
    let shop = ["appPriceSchedules", "appPrices", "appAvailabilities", "territoryAvailabilities"];
    fake.store.borrow_mut().things.retain(|t| t.app != OURS || !shop.contains(&t.kind.as_str()));
    fake.store
        .borrow_mut()
        .find("apps", OURS)
        .unwrap()
        .attributes
        .insert("contentRightsDeclaration".to_owned(), Value::Null);
    fake.store.borrow_mut().things.retain(|t| t.app != OURS || t.kind != "appStoreVersions");
    let desk = other();
    let ran = desk
        .run("store", &fake)
        .ends(1, "countries: Apple has nothing, the brief says \"CHN\", \"FRA\", \"JPN\", \"USA\"");
    assert!(!ran.said.contains("reach people at once"), "it isn't on the store yet");
    desk.store(&code(&ran), &fake).ends(0, "read back from Apple. 3 writes");
    assert_eq!(state(&fake, OURS), after());
}

#[test]
fn a_connection_lost_at_any_change() {
    for fault in [Fault::LostAfter, Fault::LostBefore, Fault::DoneBut500] {
        for at in ["POST /v1/appPriceSchedules", "PATCH /v1/territoryAvailabilities", "PATCH /v1/apps/"] {
            let (desk, fake) = (other(), apple());
            let ran = desk.run("store", &fake);
            fake.fault(at, 0, 1, fault);
            desk.store(&code(&ran), &fake).ends(0, "read back from Apple");
            assert_eq!(state(&fake, OURS), after(), "{at} {fault:?}");
            assert_eq!(fake.writes().len(), 4, "{at} {fault:?}");
        }
    }
}

#[test]
fn a_lost_change_stays_unknown_whatever_comes_after_it() {
    let (desk, fake) = (other(), apple());
    let ran = desk.run("store", &fake);
    fake.fault("PATCH /v1/apps/", 0, 1, Fault::LostAfter);
    fake.fault("GET /v1/apps/1001/appAvailabilityV2", 2, 99, Fault::Agreement);
    let ran = desk.store(&code(&ran), &fake);
    ran.ends(3, "content rights");
}

#[test]
fn what_shows_late_is_waited_for() {
    let mut fake = apple();
    fake.lag = 3;
    let shop = ["appPriceSchedules", "appPrices", "appAvailabilities", "territoryAvailabilities"];
    fake.store.borrow_mut().things.retain(|t| t.app != OURS || !shop.contains(&t.kind.as_str()));
    let desk = other();
    let ran = desk.run("store", &fake);
    desk.store(&code(&ran), &fake).ends(0, "read back from Apple. 3 writes");
    assert_eq!(state(&fake, OURS), after());
}

#[test]
fn a_country_that_is_chosen_and_closed_is_said() {
    let fake = apple();
    for t in &mut fake.store.borrow_mut().things {
        if t.kind == "territoryAvailabilities" && t.app == OURS {
            let why = if t.linked("territory") == "FRA" { "TRADER_STATUS_NOT_PROVIDED" } else { "AVAILABLE" };
            t.attributes.insert("contentStatuses".to_owned(), json!([why]));
        }
    }
    let said =
        "waiting country FRA: chosen, but Apple doesn't offer the app there: TRADER_STATUS_NOT_PROVIDED";
    Desk::new().run("store", &fake).ends(1, said);
    Desk::new().run("fill", &fake).ends(1, said);
}

#[test]
fn planned_prices_are_never_deleted() {
    let fake = apple();
    let schedule = fake.store.borrow().all("appPriceSchedules").find(|s| s.app == OURS).unwrap().id.clone();
    price(&mut fake.store.borrow_mut(), OURS, &schedule, "USA", "9.99", Some("2999-01-01"));
    for desk in [other(), Desk::new()] {
        desk.run("store", &fake).ends(2, "9.99 in USA from 2999-01-01. Setting a price would delete these");
    }
    // The only price, dated today: it may not have begun where Apple is.
    let fake = apple();
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let today = app_store::moment::day(days);
    for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "appPrices" && t.app == OURS) {
        t.attributes.insert("startDate".to_owned(), json!(today));
    }
    other().run("store", &fake).ends(2, "0.0 in USA, set for today");
    let fake = apple();
    price(&mut fake.store.borrow_mut(), OURS, &schedule, "DEU", "1.99", None);
    other().run("store", &fake).ends(2, "more than one price: 1.99 in DEU from now");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

#[test]
fn what_isnt_clear_is_asked() {
    for (from, to, question) in [
        ("price = \"0\"\nbase = \"USA\"\n", "", "store.price: what should it be?"),
        ("price = \"0\"", "price = \"free\"", "a number in quotes"),
        ("price = \"0\"", "price = \"5.00\"", "Apple has no price 5.00 in USA. Nearest: 0.99, 1.99, 4.99"),
        ("base = \"USA\"\n", "", "the country the price is meant for"),
        ("countries = \"ALL\"", "countries = \"EUROPE\"", "Apple's three letters"),
        ("countries = \"ALL\"", "countries = [\"USA\"]", "store.except: only with"),
        ("[\"CHN\"]", "[\"XYZ\"]", "Apple has no country XYZ"),
        ("new_countries = true\n", "", "countries Apple adds later?"),
        ("new_countries = true", "new_countries = false", "The API can't change that"),
        ("third_party_content = false\n", "", "store.third_party_content: what should it be?"),
        ("leave = []", "leave = [\"countries\"]", "also says to leave it"),
    ] {
        let fake = apple();
        Desk::new().with(from, to).run("fill", &fake).ends(2, question);
        assert_eq!(fake.writes(), Vec::<String>::new(), "{question}");
    }
    assert_eq!(COUNTRIES.len(), 5);
}
