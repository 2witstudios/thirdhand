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
        &["given access to cloud-managed"],
        "the key may not use the certificate Apple keeps",
        "Cloud signing needs a key with the role Admin, or App Manager with access to cloud-managed \
         distribution certificates. The Account Holder or an Admin gives it",
    ),
    (
        &["does not have permission to create"],
        "the account may not make certificates or profiles for this team",
        "The Account Holder or an Admin gives the role for it, or makes them",
    ),
    (
        &["does not have permission to modify or create app IDs"],
        "the account may not make or change the app's bundle ID",
        "The Account Holder or an Admin gives the role for it, or makes the bundle ID",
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
    (
        &["No development team is set"],
        "no team is chosen",
        "Say project.team_id in the brief. It is on developer.apple.com/account under Membership",
    ),
    (
        &["No team matching Team ID"],
        "the account isn't in this team",
        "Check project.team_id. The person looks which team the key or the account belongs to",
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
        &["conflicting settings for automatic signing"],
        "the project mixes automatic and manual signing",
        "In Signing & Capabilities, take out the fixed certificate or turn automatic signing off",
    ),
    (
        &["conflicting code signing identity"],
        "the project mixes automatic and manual signing",
        "In Signing & Capabilities, take out the fixed certificate or turn automatic signing off",
    ),
    (
        &["cannot specify an explicit provisioning profile"],
        "the project mixes automatic and manual signing",
        "In Signing & Capabilities, take out the fixed certificate or turn automatic signing off",
    ),
    (
        &["rovisioning profile", "is Xcode managed, but"],
        "Xcode made this provisioning profile, and signing by hand can't use it",
        "Make one on developer.apple.com and name it under project.profiles, or use signing = \"cloud\"",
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
        &["development team", "not support the", "apability"],
        "this kind of account may not use what the app asks for",
        "A free account can't use every capability. The person joins the Apple Developer Program, or the \
         capability comes out of the app",
    ),
    (
        &["Automatic signing can't add the", "entitlement"],
        "the app asks for something Apple gives only on request",
        "The person asks Apple for that entitlement, or it comes out of the app's entitlements file",
    ),
    (
        &["rovisioning profile", "belongs to team", "does not match"],
        "the provisioning profile is another team's",
        "Check project.team_id and project.profiles",
    ),
    (
        &["rovisioning profile", "has app ID", "does not match"],
        "the provisioning profile is for another bundle ID",
        "Name the right one for each bundle ID under project.profiles",
    ),
    (
        &["rovisioning profile", "does not match the current platform"],
        "the provisioning profile is for another platform",
        "Make one for app.platform and name it under project.profiles",
    ),
    (
        &["rovisioning profile", "is not a", "profile."],
        "the provisioning profile isn't one for the App Store",
        "Make one of the type App Store Connect and name it under project.profiles",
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
        &["rovisioning profile", "doesn't include any certificate for which"],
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
        "the certificate was revoked or has expired",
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
        &["igning certificate", "with a private key was found"],
        "this Mac has no certificate to sign for the store",
        "The person installs the team's distribution certificate with its private key, or uses signing = \
         \"cloud\", which needs none here",
    ),
    (
        &["rivate key", "signing certificate", "issing"],
        "this Mac has the certificate without its private key",
        "The person brings the key from the Mac that made it, as a .p12 file, or uses signing = \"cloud\"",
    ),
    (
        &["its private key is not installed in your keychain"],
        "this Mac has the certificate without its private key",
        "The person brings the key from the Mac that made it, as a .p12 file, or uses signing = \"cloud\"",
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
        &["No profile for team"],
        "this Mac has no provisioning profile of that name",
        "Check the name under project.profiles, or download the profile from developer.apple.com",
    ),
    (
        &["No profile matching"],
        "this Mac has no provisioning profile of that name",
        "Check the name under project.profiles, or download the profile from developer.apple.com",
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
mod tests;
