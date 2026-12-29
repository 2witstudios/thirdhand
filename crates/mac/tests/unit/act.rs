use std::time::Duration;

use objc2_application_services::AXError;

use super::*;

/// A press that wasn't answered in time may have arrived. It is never told as not sent, or it would be sent again.
#[test]
fn a_press_without_an_answer_may_be_done() {
    for left in [Duration::ZERO, Duration::from_secs(1)] {
        let until = clock::now() + left;
        let press = |error| became(Some(El::done(error, until)), false);
        for error in [AXError::CannotComplete, AXError::Failure, AXError::InvalidUIElement, AXError::NoValue]
        {
            assert!(matches!(press(error), Ok(Answer::Silent)), "{error:?}, {left:?} left");
        }
        assert!(matches!(press(AXError::Success), Ok(Answer::Told)));
        assert!(
            matches!(press(AXError::ActionUnsupported), Err(No::Cannot(_))),
            "it says that there is none"
        );
    }
    assert!(matches!(became(None, false), Ok(Answer::Silent)), "no answer at all");
}
