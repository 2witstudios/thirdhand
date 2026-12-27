//! The TestFlight groups that get every build by themselves, as soon as it is uploaded.

use serde_json::Value;

use crate::apple::Apple;
use crate::look::id;
use crate::trouble::Trouble;

/// A TestFlight group that gets every build by itself: Apple's id, the name, and whether anyone can join by a link.
pub(crate) type Group = (String, String, bool);

/// The app, and the groups that the person was told of.
pub(crate) type Told<'a> = (&'a Value, Vec<Group>);

/// Stops when somebody would get the build of whom the person wasn't told.
pub(crate) fn nobody_else(apple: &Apple<'_>, told: Option<&Told<'_>>) -> Result<(), Trouble> {
    let Some((app, told)) = told else { return Ok(()) };
    let new = |g: &Group| !told.iter().any(|t| t.0 == g.0 && t.1 == g.1 && (t.2 || !g.2));
    let new: Vec<String> =
        testers(apple, app)?.iter().filter(|g| new(g)).map(|g| apple.quotes().shown(&g.1)).collect();
    if new.is_empty() {
        return Ok(());
    }
    Err(Trouble::Failed(format!(
        "These TestFlight groups would get the build, or let anyone in, and didn't when the person was asked: {}. The \
         upload wasn't completed. Run this again: it asks anew",
        new.join(", ")
    )))
}

/// All of them.
pub(crate) fn testers(apple: &Apple<'_>, app: &Value) -> Result<Vec<Group>, Trouble> {
    let groups = apple.list(&format!("/v1/apps/{}/betaGroups", id(app)))?;
    let all = groups.iter().filter(|g| g["attributes"]["hasAccessToAllBuilds"] == true);
    let about = |g: &Value| {
        let name = g["attributes"]["name"].as_str().unwrap_or("?").to_owned();
        (id(g).to_owned(), name, g["attributes"]["publicLinkEnabled"] == true)
    };
    Ok(all.map(about).collect())
}
