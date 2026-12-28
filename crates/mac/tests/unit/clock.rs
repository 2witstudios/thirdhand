use super::*;

#[test]
fn the_uptime_counts_from_when_the_computer_was_turned_on() {
    let said = std::process::Command::new("sysctl").args(["-n", "kern.boottime"]).output().unwrap().stdout;
    // "{ sec = 1700000000, usec = 0 } …"
    let said = String::from_utf8(said).unwrap();
    let on: u64 = said.split(['=', ',']).nth(1).unwrap().trim().parse().unwrap();
    let by_date = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() - on;
    // That one is moved when the date is set right, so it is only about the same.
    assert!(uptime().unwrap().as_secs().abs_diff(by_date) < 120, "{:?} and {by_date} s", uptime());
}
