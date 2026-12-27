//! Names what stopped Xcode, from its own words, and says what mends it and who can.

/// Words Xcode writes, all of which have to be there; what that is; what to do.
const KNOWN: &[(&[&str], &str, &str)] = &[
    (
        &["Program License Agreement"],
        "an agreement with Apple is waiting",
        "The Account Holder accepts it at developer.apple.com/account. Nobody else can",
    ),
    (
        &["PLA Update available"],
        "an agreement with Apple is waiting",
        "The Account Holder accepts it at developer.apple.com/account. Nobody else can",
    ),
    (
        &["agreed to the Xcode license"],
        "this Mac hasn't accepted Xcode's licence",
        "The person runs: sudo xcodebuild -license",
    ),
    (
        &["Cloud signing permission error"],
        "the key may not use the certificate Apple keeps",
        "Cloud signing needs a key with the role Admin, or App Manager with access to cloud-managed \
         distribution certificates. The Account Holder or an Admin gives it",
    ),
    (
        &["Unable to authenticate with App Store Connect"],
        "Apple doesn't accept the key",
        "Check the key's ID, the issuer ID and that the key wasn't revoked",
    ),
    (
        &["Authentication credentials are missing or invalid"],
        "Apple doesn't accept the key",
        "Check the key's ID, the issuer ID and that the key wasn't revoked",
    ),
    (
        &["maximum number of certificates"],
        "the team has as many certificates as Apple allows",
        "The person decides which old one to revoke, or uses signing = \"cloud\", which needs none here",
    ),
    (
        &["requires a development team"],
        "no team is chosen",
        "Say project.team_id in the brief. It is on developer.apple.com/account under Membership",
    ),
    // A Mac app without a team is archived all the same, signed to run on that Mac only.
    (
        &["No Team Found in Archive"],
        "no team is chosen",
        "Say project.team_id in the brief. It is on developer.apple.com/account under Membership",
    ),
    (
        &["conflicting provisioning settings"],
        "the project mixes automatic and manual signing",
        "In Signing & Capabilities, take out the fixed certificate or turn automatic signing off",
    ),
    (
        &["errSecInternalComponent"],
        "the keychain with the certificate is locked for this session",
        "The person unlocks it, or uses signing = \"cloud\"",
    ),
    (
        &["User interaction is not allowed"],
        "the keychain with the certificate is locked for this session",
        "The person unlocks it, or uses signing = \"cloud\"",
    ),
    (
        &["cannot be registered to your development team"],
        "the bundle ID belongs to another team, or isn't free",
        "Check app.bundle_id and project.team_id. The person decides on another bundle ID",
    ),
    (
        &["rovisioning profile", "doesn't include", "entitlement"],
        "the provisioning profile doesn't allow what the app asks for",
        "Turn the capability on for the bundle ID, then make the profile again. signing = \"cloud\" does both",
    ),
    (
        &["rovisioning profile", "doesn't support", "apability"],
        "the provisioning profile doesn't allow what the app asks for",
        "Turn the capability on for the bundle ID, then make the profile again. signing = \"cloud\" does both",
    ),
    (
        &["rovisioning profile", "doesn't include signing certificate"],
        "the provisioning profile was made for another certificate",
        "Make the profile again with the certificate this Mac has, or use signing = \"cloud\"",
    ),
    (
        &["rovisioning profile", "expired"],
        "the provisioning profile has expired",
        "Make it again on developer.apple.com, or use signing = \"cloud\"",
    ),
    (
        &["certificate", "revoked"],
        "the certificate was revoked",
        "Make a new one, or use signing = \"cloud\"",
    ),
    (
        &["no devices"],
        "Apple makes the profile for archiving only for a team with a registered device",
        "The person registers one iPhone or iPad on developer.apple.com, once",
    ),
    (
        &["No signing certificate"],
        "this Mac has no certificate to sign for the store",
        "The person installs the team's distribution certificate with its private key, or uses signing = \
         \"cloud\", which needs none here",
    ),
    (
        &["No profiles for"],
        "there is no App Store provisioning profile for this app",
        "signing = \"cloud\" lets Xcode make one. With \"local\", make it on developer.apple.com and name it \
         under project.profiles",
    ),
    (
        &["requires a provisioning profile"],
        "there is no App Store provisioning profile for this app",
        "signing = \"cloud\" lets Xcode make one. With \"local\", make it on developer.apple.com and name it \
         under project.profiles",
    ),
    (
        &["No Accounts"],
        "Xcode here is signed in to no account",
        "Use signing = \"cloud\" with the key. Or the person signs in, in Xcode's settings",
    ),
    (
        &["No Account for Team"],
        "Xcode here has no account in this team",
        "Check project.team_id. Then use signing = \"cloud\" with the key, or the person signs in, in Xcode",
    ),
    (
        &["does not contain a scheme named"],
        "the project has no such scheme",
        "List them with: xcodebuild -list. The person says which",
    ),
    (
        &["Unable to find a destination"],
        "the scheme doesn't build for this platform, or this Mac lacks the platform",
        "Check app.platform and the scheme. A missing platform: xcodebuild -downloadPlatform iOS",
    ),
    (&["No space left on device"], "the disk is full", "Free some space, then build again"),
];

/// Every known problem in what Xcode wrote, each once.
pub(crate) fn name(log: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    // Xcode writes both kinds of apostrophe.
    let log = log.replace('\u{2019}', "'");
    for (words, what, mend) in KNOWN {
        if log.lines().any(|line| words.iter().all(|w| line.contains(w))) {
            let said = format!("{what}. {mend}");
            if !found.contains(&said) {
                found.push(said);
            }
        }
    }
    found
}

/// Xcode's own lines about errors, each once, for what isn't known here.
pub(crate) fn errors(log: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in log.lines().map(str::trim).filter(|l| l.contains("error: ") || l.contains("error:\t")) {
        if !found.iter().any(|f| f == line) && found.len() < 20 {
            found.push(line.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_problem_has_its_name() {
        for (log, says) in [
            (
                "error: exportArchive: No profiles for 'com.example.notes' were found",
                "no App Store provisioning",
            ),
            ("error: exportArchive No Team Found in Archive", "no team is chosen"),
            (
                "error: Signing for \"Notes\" requires a development team. Select a development team in the \
                 Signing & Capabilities editor.",
                "no team is chosen",
            ),
            (
                "error: exportArchive No signing certificate \"iOS Distribution\" found",
                "no certificate to sign for the store",
            ),
            (
                "error: Provisioning profile \"Notes\" doesn\u{2019}t include the aps-environment entitlement.",
                "doesn't allow what the app asks for",
            ),
            (
                "error: exportArchive Cloud signing permission error",
                "may not use the certificate Apple keeps",
            ),
            (
                "error: Your team has no devices from which to generate a provisioning profile.",
                "registered device",
            ),
            ("Notes.app: errSecInternalComponent", "locked for this session"),
        ] {
            let named = name(log);
            assert!(named.len() == 1 && named[0].contains(says), "{log}: {named:?}");
        }
        assert_eq!(name("** ARCHIVE SUCCEEDED **"), Vec::<String>::new());
        // The words of one problem have to be in one line.
        assert!(name("the certificate is good\nthe build was revoked").is_empty());
    }

    #[test]
    fn what_isnt_known_is_quoted_once() {
        let log = "a.swift:1:2: error: no such thing\nnote: x\na.swift:1:2: error: no such thing\n";
        assert_eq!(errors(log), ["a.swift:1:2: error: no such thing"]);
    }
}
