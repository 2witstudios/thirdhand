use super::*;

#[test]
fn a_token_names_its_process() {
    let (here, _there) = std::os::unix::net::UnixStream::pair().unwrap_or_else(|e| unreachable!("{e}"));
    let token = peer(&here).unwrap_or_default();
    assert_eq!(number(&token), Some(std::process::id()));
}
