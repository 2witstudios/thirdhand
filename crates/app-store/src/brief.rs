//! The written brief: every value the person decided. What it doesn't say is a question, never a guess.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;
use toml::value::Datetime;
pub use xcode_build::project::Project;

/// The whole brief: one version of one app on one platform.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    /// The one app this may touch.
    pub app: App,
    /// The names of the secrets. Never the secrets.
    pub access: Access,
    /// The version.
    pub release: Release,
    /// The parts to leave as they are at Apple, by name. See `PARTS`.
    #[serde(default)]
    pub leave: BTreeSet<String>,
    /// The store's words and pictures, by Apple's code for the language, such as `en-US`.
    #[serde(default)]
    pub language: BTreeMap<String, Language>,
    /// Where the store lists the app.
    pub categories: Option<Categories>,
    /// Apple's own names and answers.
    pub age_rating: Option<BTreeMap<String, Value>>,
    /// Encryption that needs papers.
    pub encryption: Option<Encryption>,
    /// Who tests the build.
    pub testflight: Option<Testflight>,
    /// What App Review needs.
    pub review: Option<Review>,
    /// What the store asks for the app, and where. Only `store` writes it.
    pub store: Option<Store>,
    /// How the app is built. Only `build` needs it.
    pub project: Option<Project>,
    /// The App Privacy answers. Only `declare` asks for them.
    pub privacy: Option<Privacy>,
    /// What App Store Connect asks for a new app.
    pub new_app: Option<NewApp>,
}

/// What the app and its partners collect, in Apple's words. For the whole app, all versions and platforms.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Privacy {
    /// Whether anything is.
    pub collects: Option<bool>,
    /// Each type of data, by Apple's name.
    #[serde(default)]
    pub types: BTreeMap<String, Collected>,
}

/// One type of data.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Collected {
    /// What for, by Apple's names.
    pub purposes: Option<Vec<String>>,
    /// Whether it is linked to the user's identity.
    pub linked: Option<bool>,
    /// Whether it is used for tracking.
    pub tracking: Option<bool>,
}

/// A new app's record, which no API makes. The bundle ID and the platform are the brief's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewApp {
    /// Its name on the store.
    pub name: Option<String>,
    /// The primary language, by Apple's code.
    pub language: Option<String>,
    /// The person's own name for it, which nobody else sees and nothing changes later.
    pub sku: Option<String>,
    /// `FULL` or `LIMITED`: who of the team can see it.
    pub access: Option<String>,
    /// For `LIMITED`: who.
    pub people: Option<Vec<String>>,
}

/// What belongs to the app and changes the store at once.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    /// In the base country's currency, such as "4.99". "0" is free.
    pub price: Option<String>,
    /// The country the price is meant for, in Apple's three letters.
    pub base: Option<String>,
    /// Where people can get the app: `ALL`, or a list.
    pub countries: Option<Countries>,
    /// With `ALL`: but not here.
    #[serde(default)]
    pub except: Vec<String>,
    /// Whether it goes to countries Apple adds later.
    pub new_countries: Option<bool>,
    /// Whether the app has or shows content of others.
    pub third_party_content: Option<bool>,
}

/// Where people can get the app.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Countries {
    /// `ALL`.
    Word(String),
    /// Apple's three letters for each.
    These(Vec<String>),
}

/// The one app this may touch.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    /// Exactly as in the project.
    pub bundle_id: String,
    /// The number in the app's address at App Store Connect.
    pub apple_id: Option<String>,
    /// `IOS` (iPhone and iPad) or `MAC_OS`.
    pub platform: String,
}

/// The names of the secrets.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    /// Says which key it is.
    pub key_id: String,
    /// Only a team key has one.
    pub issuer_id: Option<String>,
    /// The environment variable that holds the contents of the `.p8` file.
    pub key_secret: String,
}

/// The version.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    /// What people see, such as 1.2.0.
    pub version: String,
    /// The first version on this platform, which has no "What's new".
    pub first: Option<bool>,
    /// The build number.
    pub build: Option<String>,
    /// `MANUAL`, `AFTER_APPROVAL` or `SCHEDULED`.
    pub release: Option<String>,
    /// For `SCHEDULED`: a full hour, with its time zone.
    pub date: Option<Datetime>,
    /// To a growing share of people over seven days.
    pub phased: Option<bool>,
    /// Such as "2026 Example Ltd".
    pub copyright: Option<String>,
}

/// One language of the store page.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    /// The app's name.
    pub name: Option<String>,
    /// The line under the name.
    pub subtitle: Option<String>,
    /// A public page.
    pub privacy_policy_url: Option<String>,
    /// The long text.
    pub description: Option<String>,
    /// Search words, with commas.
    pub keywords: Option<String>,
    /// The line above the description, which can change without a review.
    pub promotional_text: Option<String>,
    /// What's new in this version.
    pub whats_new: Option<String>,
    /// A public page.
    pub support_url: Option<String>,
    /// A public page.
    pub marketing_url: Option<String>,
    /// Files in the order shown, by Apple's name for the slot, such as `IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE`.
    pub screenshots: Option<BTreeMap<String, Vec<String>>>,
    /// The same for videos.
    pub previews: Option<BTreeMap<String, Vec<String>>>,
}

/// Where the store lists the app, in Apple's names, such as `PRODUCTIVITY`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Categories {
    /// The first.
    pub primary: String,
    /// The second. An empty text means none.
    pub secondary: String,
    /// Two at most, for games.
    pub primary_sub: Option<Vec<String>>,
    /// Two at most, for games.
    pub secondary_sub: Option<Vec<String>>,
}

/// Encryption that needs papers.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encryption {
    /// No, for an app without encryption or with only the exempt kind, such as Apple's own HTTPS.
    pub uses_non_exempt: bool,
}

/// Who tests the build.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Testflight {
    /// Groups that exist, by name. They get the build at once.
    pub groups: Vec<String>,
}

/// What App Review needs.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    /// Whom Apple asks for.
    pub first_name: String,
    /// Whom Apple asks for.
    pub last_name: String,
    /// Where Apple writes.
    pub email: String,
    /// Where Apple calls, with `+` and the country.
    pub phone: String,
    /// What a reviewer has to know. An empty text means nothing.
    pub notes: String,
    /// Whether the app asks to sign in.
    pub demo_needed: bool,
    /// The environment variables with the demo account's name and password.
    pub demo_secrets: Option<Demo>,
}

/// The names of the demo account's secrets.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demo {
    /// The variable with the name.
    pub name: String,
    /// The variable with the password.
    pub password: String,
}

/// What `leave` may name.
pub const PARTS: &[&str] = &[
    "build",
    "release",
    "phased",
    "copyright",
    "name",
    "subtitle",
    "privacy_policy_url",
    "description",
    "keywords",
    "promotional_text",
    "whats_new",
    "support_url",
    "marketing_url",
    "screenshots",
    "previews",
    "categories",
    "age_rating",
    "encryption",
    "testflight",
    "review",
    "price",
    "countries",
    "content_rights",
    // What Apple has and the brief doesn't mention.
    "other_languages",
    "other_slots",
];

impl Brief {
    /// Reads the text. The error says where and what, but not what stands there: it could be a secret.
    pub fn read(text: &str) -> Result<Brief, String> {
        // Some editors on Windows begin a file with a mark and end its lines in two signs. Neither is the person's.
        let text = &text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n");
        let mut brief: Brief = toml::from_str(text).map_err(|e| {
            let line = e.span().map_or(0, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
            let what = e.message();
            let what = match what.split_once("expected") {
                Some((_, rest)) if what.starts_with("invalid") => format!("expected{rest}"),
                _ => what.to_owned(),
            };
            format!("line {line} of the brief: {what}")
        })?;
        for language in brief.language.values_mut() {
            for text in language.texts_mut().into_iter().flatten() {
                // Empty lines around a text belong to the brief, not to the text.
                *text = text.replace("\r\n", "\n").trim().to_owned();
            }
        }
        if let Some(review) = &mut brief.review {
            review.notes = review.notes.replace("\r\n", "\n").trim().to_owned();
        }
        Ok(brief)
    }

    /// Whether the person said to leave this alone.
    pub fn leaves(&self, part: &str) -> bool {
        self.leave.contains(part)
    }
}

impl Language {
    fn texts_mut(&mut self) -> [&mut Option<String>; 9] {
        [
            &mut self.name,
            &mut self.subtitle,
            &mut self.privacy_policy_url,
            &mut self.description,
            &mut self.keywords,
            &mut self.promotional_text,
            &mut self.whats_new,
            &mut self.support_url,
            &mut self.marketing_url,
        ]
    }

    /// The texts with their names in the brief.
    pub fn texts(&self) -> [(&'static str, &Option<String>); 9] {
        [
            ("name", &self.name),
            ("subtitle", &self.subtitle),
            ("privacy_policy_url", &self.privacy_policy_url),
            ("description", &self.description),
            ("keywords", &self.keywords),
            ("promotional_text", &self.promotional_text),
            ("whats_new", &self.whats_new),
            ("support_url", &self.support_url),
            ("marketing_url", &self.marketing_url),
        ]
    }
}
