use super::*;

/// Xcode 27.2's own sentences, copied out of its programs, with a practice app's names filled in.
const XCODE: &[(&str, &str)] = &[
    ("Cloud signing permission error", "may not use the certificate Apple keeps"),
    (
        "You haven\u{2019}t been given access to cloud-managed distribution certificates.",
        "may not use the certificate Apple keeps",
    ),
    (
        "Team \"Example\" does not have permission to create \"iOS App Store\" provisioning profiles.",
        "may not make certificates or profiles",
    ),
    (
        "Your account does not have permission to create Apple Distribution certificates.",
        "may not make certificates or profiles",
    ),
    (
        "Your account does not have permission to modify or create app IDs.",
        "may not make or change the app's",
    ),
    (
        "Your account has reached the maximum number of certificates. To create a new one, you must choose a \
         certificate to revoke.",
        "as many certificates as Apple allows",
    ),
    ("Signing for \"Notes\" requires a development team.", "no team is chosen"),
    ("No development team is set. Select a team in the Signing & Capabilities editor.", "no team is chosen"),
    ("No team matching Team ID \"TEAM123456\"", "isn't in this team"),
    ("Notes has conflicting provisioning settings.", "mixes automatic and manual"),
    ("\"Notes\" has conflicting settings for automatic signing.", "mixes automatic and manual"),
    (
        "Notes is automatically signed for development, but a conflicting code signing identity Apple \
         Distribution has been manually specified.",
        "mixes automatic and manual",
    ),
    (
        "Targets using Xcode Managed signing cannot specify an explicit provisioning profile. Clear the \
         PROVISIONING_PROFILE build setting or switch to Manual.",
        "mixes automatic and manual",
    ),
    (
        "Provisioning profile \"Notes\" is Xcode managed, but signing settings require a manually managed profile.",
        "signing by hand can't use it",
    ),
    (
        "The app identifier \"com.example.notes\" cannot be registered to your development team because it is not \
         available. Change your bundle identifier to a unique string to try again.",
        "belongs to another team",
    ),
    (
        "Your development team, \"Example\", does not support the Push Notifications capability.",
        "this kind of account",
    ),
    (
        "Automatic signing can't add the com.apple.developer.carplay-audio entitlement to your provisioning \
         profile. ",
        "only on request",
    ),
    (
        "Provisioning profile \"Notes\" belongs to team \"Other\", which does not match the selected team \
         \"Example\".",
        "another team's",
    ),
    (
        "Provisioning profile \"Notes\" has app ID \"com.example.other\", which does not match the bundle ID \
         \"com.example.notes\".",
        "another bundle ID",
    ),
    (
        "Provisioning profile \"Notes\" has platforms iOS, which does not match the current platform \"macOS\".",
        "another platform",
    ),
    ("Provisioning profile \"Notes\" is not an \"iOS App Store\" profile.", "isn't one for the App Store"),
    (
        "Provisioning profile \"Notes\" doesn't include any certificate for which the matching private key is \
         installed in the keychain.",
        "made for another certificate",
    ),
    (
        "Provisioning profile \"Notes\" doesn't support the Push Notifications capability.",
        "doesn't allow what the app asks for",
    ),
    ("Provisioning profile \"Notes\" expired on Jan 2, 2026.", "profile has expired"),
    (
        "Signing certificate \"Apple Distribution: Example\", serial number \"0A\", is not valid for code \
         signing. It may have been revoked or expired.",
        "revoked or has expired",
    ),
    ("No signing certificate \"iOS Distribution\" found", "no certificate to sign for the store"),
    (
        "No \"iOS Distribution\" signing certificate matching team ID \"TEAM123456\" with a private key was found.",
        "no certificate to sign for the store",
    ),
    ("Private key for signing certificate \"Apple Distribution\" is missing.", "without its private key"),
    ("Missing private key for signing certificate.", "without its private key"),
    (
        "Your account already has an Apple Distribution signing certificate for this machine, but its private \
         key is not installed in your keychain. Xcode can create a new one after revoking your existing \
         certificate.",
        "without its private key",
    ),
    ("No profiles for 'com.example.notes' were found", "no App Store provisioning"),
    ("No profile for team 'TEAM123456' matching 'Notes Store' found", "no provisioning profile of that name"),
    ("No profile matching 'Notes Store' found", "no provisioning profile of that name"),
    ("\"Notes\" requires a provisioning profile.", "no App Store provisioning"),
    ("No Accounts", "signed in to no account"),
    ("No Account for Team \"TEAM123456\".", "no account in this team"),
];

/// Not found in Xcode's own files, or put together there from parts: a hosted Mac wrote the first, people quote
/// the others.
const ELSEWHERE: &[(&str, &str)] = &[
    ("exportArchive No Team Found in Archive", "no team is chosen"),
    ("Your team has no devices from which to generate a provisioning profile.", "registered device"),
    ("Notes.app: errSecInternalComponent", "locked for this session"),
    ("Notes.app: User interaction is not allowed.", "locked for this session"),
    ("Unable to process request - PLA Update available", "agreement with Apple"),
    ("The latest Program License Agreement has to be accepted.", "agreement with Apple"),
    ("You have not agreed to the Xcode license agreements.", "Xcode's licence"),
    ("Unable to authenticate with App Store Connect", "doesn't accept the key"),
    ("Authentication credentials are missing or invalid.", "doesn't accept the key"),
    (
        "Provisioning profile \"Notes\" doesn\u{2019}t include the aps-environment entitlement.",
        "doesn't allow what the app asks for",
    ),
    (
        "Provisioning profile \"Notes\" doesn't include signing certificate \"Apple Distribution\".",
        "made for another certificate",
    ),
    ("The project named \"Notes\" does not contain a scheme named \"Phone\".", "no such scheme"),
    ("Unable to find a destination matching the provided destination specifier", "for this platform"),
    ("write: No space left on device", "the disk is full"),
];

#[test]
fn each_problem_has_its_name_and_only_that() {
    for (words, says) in XCODE.iter().chain(ELSEWHERE) {
        let named = name(&format!("error: {words}"));
        assert!(named.len() == 1 && named[0].contains(says), "{words}: {named:?}");
    }
    assert_eq!(name("** ARCHIVE SUCCEEDED **"), Vec::<String>::new());
    // The words of one problem have to be in one line.
    assert!(name("the certificate is good\nthe build was revoked").is_empty());
}

#[test]
fn no_problem_is_known_without_an_example() {
    for (words, what, _) in KNOWN {
        let has = |(line, _): &(&str, &str)| {
            let line = line.replace('\u{2019}', "'");
            words.iter().all(|w| line.contains(w))
        };
        assert!(XCODE.iter().chain(ELSEWHERE).any(has), "{words:?}: {what}");
    }
}

#[test]
fn what_isnt_known_is_quoted_once() {
    let log = "a.swift:1:2: error: no such thing\nnote: x\na.swift:1:2: error: no such thing\n";
    assert_eq!(errors(log), ["a.swift:1:2: error: no such thing"]);
}
