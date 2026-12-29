//! Hears introductions as thirdhand does, on behalf of the team in `TEAM`, and says what became of each. A thirdhand that was built on a
//! hosted machine has no team, so `app/mac/tests/attacks.py` tries a signed PurePoint against this. launchd starts it there.
#![allow(clippy::unwrap_used)]

#[cfg(target_os = "macos")]
fn main() {
    use mac_app::introduce::{Wants, listen, number};
    use mac_app::signature::Wanted;

    let Ok(team) = std::env::var("TEAM") else { return println!("not run: attacks.py starts it") };
    // The version under test, as `SINCE` will have it.
    let since = format!("and info [CFBundleShortVersionString] >= \"{}\"", std::env::var("SINCE").unwrap());
    let wants = Wants {
        app: Wanted::from_team(&team, "com.2witstudios.PurePoint", &since).unwrap(),
        any: Wanted::from_team(&team, "com.2witstudios.PurePoint", "").unwrap(),
        daemon: Wanted::from_team(&team, "pu-engine", "").unwrap(),
    };
    let service = std::env::var("SERVICE").unwrap();
    let _heard = listen(&service, Ok(wants), |judged| match judged {
        Ok(token) => println!("vouched {}", number(token).unwrap()),
        Err(why) => println!("refused {why}"),
    });
    println!("listening");
    loop {
        std::thread::park();
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("not run: this isn't a Mac");
}
