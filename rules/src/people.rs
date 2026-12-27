//! Nothing here may say who someone is. Email addresses and home folders are what slips in;
//! a name can't be looked for without writing it down.

/// Addresses that belong to nobody: reserved for examples, or made to be published.
const PUBLIC: [&str; 6] = [
    "example.com",
    "example.org",
    "example.net",
    "users.noreply.github.com",
    "noreply@github.com",
    "noreply@anthropic.com",
];
/// Folders of hosted machines and of nobody.
const NOBODY: [&str; 7] = ["runner", "runneradmin", "runner-admin", "shared", "public", "you", "me"];

/// Email addresses and home folders in a text.
pub fn personal(place: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (n, line) in (1..).zip(text.lines()) {
        let mut report = |what: &str| found.push(format!("{place}:{n}: {what}"));
        for word in line.split(|c: char| !(c.is_ascii_alphanumeric() || "@.-_+".contains(c))) {
            if address(word) {
                report("an email address");
            }
        }
        for home in ["/Users/", "/home/", "\\Users\\", "\\\\Users\\\\"] {
            for (at, _) in line.match_indices(home) {
                let rest = &line[at + home.len()..];
                let who =
                    rest.split(|c: char| !(c.is_alphanumeric() || "-_.".contains(c))).next().unwrap_or("");
                if !who.is_empty() && !NOBODY.contains(&who.to_lowercase().as_str()) {
                    report("somebody's home folder");
                }
            }
        }
    }
    found
}

fn address(word: &str) -> bool {
    let word = word.trim_matches(['.', '-']);
    let Some((who, host)) = word.split_once('@') else { return false };
    let end = host.rsplit('.').next().unwrap_or("");
    let real = !who.is_empty()
        && host.contains('.')
        && end.len() > 1
        && end.chars().all(|c| c.is_ascii_alphabetic());
    // Image files made for sharp screens look the same.
    real && !["png", "jpg", "icns"].contains(&end) && !PUBLIC.iter().any(|p| word.ends_with(p))
}
