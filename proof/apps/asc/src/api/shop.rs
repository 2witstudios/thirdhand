//! Price, countries and content rights at Apple.

use serde_json::{Value, json};

use super::rules::no;
use super::store::{Store, to};
use super::{Fake, Refusal, page};

/// Few countries and few prices, but one of everything that matters.
pub const COUNTRIES: [&str; 5] = ["CHN", "DEU", "FRA", "JPN", "USA"];
const PRICES: [&str; 5] = ["0.0", "0.99", "1.99", "4.99", "9.99"];

/// A free app from the USA, everywhere but in China.
pub(super) fn stock(s: &mut Store, app: &str) {
    if s.all("territories").count() == 0 {
        for country in COUNTRIES {
            s.name(country, "territories", json!({ "currency": "USD" }));
        }
    }
    points(s, app);
    sell(s, app);
}

/// Free, meant for the USA, everywhere but in China.
pub(crate) fn sell(s: &mut Store, app: &str) {
    let base = json!({ "app": to("apps", app), "baseTerritory": to("territories", "USA") });
    let schedule = s.add(app, "appPriceSchedules", json!({}), base);
    price(s, app, &schedule, "USA", "0.0", None);
    let new = json!({ "availableInNewTerritories": true });
    let all = s.add(app, "appAvailabilities", new, json!({ "app": to("apps", app) }));
    for country in COUNTRIES {
        let about = json!({ "available": country != "CHN", "releaseDate": null, "preOrderEnabled": false });
        let links = json!({ "appAvailability": to("appAvailabilities", &all), "territory": to("territories", country) });
        s.add(app, "territoryAvailabilities", about, links);
    }
}

/// Every price an app could have.
pub(crate) fn points(s: &mut Store, app: &str) {
    for country in COUNTRIES {
        for price in PRICES {
            let point =
                s.add(app, "appPricePoints", json!({ "customerPrice": price, "proceeds": "0" }), Value::Null);
            let links = json!({ "app": to("apps", app), "territory": to("territories", country) });
            s.find("appPricePoints", &point).unwrap().links = links.as_object().cloned().unwrap();
        }
    }
}

/// Adds a price to a schedule, from a day on or from the beginning.
pub fn price(s: &mut Store, app: &str, schedule: &str, country: &str, amount: &str, from: Option<&str>) {
    let point = s
        .all("appPricePoints")
        .find(|p| p.app == app && p.linked("territory") == country && p.text("customerPrice") == amount);
    let point = point.unwrap().id.clone();
    let links = json!({ "appPriceSchedule": to("appPriceSchedules", schedule),
        "appPricePoint": to("appPricePoints", &point), "territory": to("territories", country) });
    s.add(app, "appPrices", json!({ "manual": true, "startDate": from, "endDate": null }), links);
}

/// Someone ends the sale in a country.
pub fn take_out(s: &mut Store, app: &str, country: &str) {
    let entry = s
        .things
        .iter_mut()
        .find(|t| t.kind == "territoryAvailabilities" && t.app == app && t.linked("territory") == country);
    entry.unwrap().attributes.insert("available".to_owned(), json!(false));
}

impl Fake {
    /// The prices of a schedule, with what they point to.
    pub(super) fn prices(&self, schedule: &str, query: &str) -> (u16, Value) {
        let mut store = self.store.borrow_mut();
        let mut prices = store.under(schedule, "manualPrices");
        prices.retain(|p| {
            let left = &mut store.find("appPrices", &p.id).unwrap().unseen;
            *left = left.saturating_sub(1);
            p.unseen == 0
        });
        let (status, mut out) =
            page(prices.iter().map(|p| p.show("appPricePoint,territory")).collect(), query);
        let points = prices.iter().map(|p| p.linked("appPricePoint"));
        let points = points.filter_map(|id| store.all("appPricePoints").find(|t| t.id == id));
        out["included"] = points.map(|p| p.show("")).collect();
        (status, out)
    }

    /// A new schedule takes the place of the old one, with everything that was planned in it.
    pub(super) fn schedule(&self, store: &mut Store, body: &Value) -> Result<(u16, Value), Refusal> {
        let links = &body["data"]["relationships"];
        let app = links["app"]["data"]["id"].as_str().unwrap().to_owned();
        let base = links["baseTerritory"]["data"].clone();
        store
            .things
            .retain(|t| t.app != app || !["appPriceSchedules", "appPrices"].contains(&t.kind.as_str()));
        let of = json!({ "app": to("apps", &app), "baseTerritory": base });
        let schedule = store.add(&app, "appPriceSchedules", json!({}), of);
        for one in body["included"].as_array().unwrap() {
            let point = one["relationships"]["appPricePoint"]["data"]["id"].as_str().unwrap();
            let point = store.find("appPricePoints", point).unwrap().clone();
            if point.app != app {
                return no("ENTITY_ERROR.RELATIONSHIP.INVALID", "a price of another app");
            }
            price(store, &app, &schedule, point.linked("territory"), point.text("customerPrice"), None);
        }
        self.late(store, &app, &["appPriceSchedules", "appPrices"]);
        Ok((201, json!({ "data": store.find("appPriceSchedules", &schedule).unwrap().show("") })))
    }

    pub(super) fn offer(&self, store: &mut Store, body: &Value) -> Result<(u16, Value), Refusal> {
        let data = &body["data"];
        let app = data["relationships"]["app"]["data"]["id"].as_str().unwrap().to_owned();
        if store.all("appAvailabilities").any(|a| a.app == app) {
            return no("ENTITY_ERROR.RELATIONSHIP.INVALID", "there is one already");
        }
        let said = body["included"].as_array().unwrap();
        if said.len() != COUNTRIES.len() {
            return no("ENTITY_ERROR.RELATIONSHIP.INVALID", "every territory has to be named");
        }
        let all = store.add(
            &app,
            "appAvailabilities",
            data["attributes"].clone(),
            json!({ "app": to("apps", &app) }),
        );
        for one in said {
            let links = json!({ "appAvailability": to("appAvailabilities", &all),
                "territory": one["relationships"]["territory"]["data"] });
            store.add(&app, "territoryAvailabilities", one["attributes"].clone(), links);
        }
        self.late(store, &app, &["territoryAvailabilities"]);
        Ok((201, json!({ "data": store.find("appAvailabilities", &all).unwrap().show("") })))
    }

    /// New things show only after some looks, and not all at once.
    fn late(&self, store: &mut Store, app: &str, kinds: &[&str]) {
        for (n, t) in (0..).zip(store.things.iter_mut().filter(|t| t.app == app)) {
            if kinds.contains(&t.kind.as_str()) {
                t.unseen = if self.lag == 0 { 0 } else { self.lag + n % 2 };
            }
        }
    }
}
