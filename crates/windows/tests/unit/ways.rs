use super::*;

#[test]
fn only_a_refusal_says_that_nothing_was_done() {
    let said = |code: u32| after(&Error::from(windows::core::HRESULT(code as i32)));
    assert_eq!(said(UIA_E_ELEMENTNOTENABLED), Err(No::Disabled));
    assert!(matches!(said(UIA_E_NOTSUPPORTED), Err(No::Cannot(_))));
    assert!(matches!(said(E_NOTIMPL.0 as u32), Err(No::Cannot(_))));
    // It gave up waiting, the button is gone, or its app has failed or is gone: each can come after it was done.
    let gone = [UIA_E_TIMEOUT, UIA_E_ELEMENTNOTAVAILABLE];
    for code in gone.into_iter().chain([UIA_E_INVALIDOPERATION, E_FAIL.0 as u32, 0x8007_06BE]) {
        assert_eq!(said(code), Ok(Answer::Silent), "{code:x}");
    }
}
