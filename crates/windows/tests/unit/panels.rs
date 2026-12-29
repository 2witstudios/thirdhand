use super::*;

fn key(text: &str) -> Chord {
    Chord::parse(text).expect("a key")
}

/// In the list only what moves goes: a letter could go into a name that has just been opened for writing.
#[test]
fn which_keys_go_where_in_a_window_for_files() {
    use Place::*;
    for moves in ["down", "tab", "pageup", "end"] {
        assert!([Path, Search, Button, List].iter().all(|p| goes(*p, &key(moves))), "{moves}");
    }
    for elsewhere in ["f2", "delete", "ctrl+c", "ctrl+v", "ctrl+x", "ctrl+z", "a", "return", "space"] {
        assert!(!goes(List, &key(elsewhere)), "{elsewhere} in the list");
    }
    for everywhere in ["f2", "ctrl+shift+n", "ctrl+z", "shift+f10", "alt+return", "shift+delete"] {
        assert!([Path, Search, Button, List].iter().all(|p| !goes(*p, &key(everywhere))), "{everywhere}");
    }
    for writes in ["a", "space", "backspace", "delete", "return"] {
        assert!(goes(Path, &key(writes)) && goes(Search, &key(writes)), "{writes}");
    }
    assert!(goes(Button, &key("space")) && goes(Button, &key("return")) && !goes(Button, &key("a")));
}

/// What isn't known to have the cursor gets no key at all.
#[test]
fn nothing_goes_where_the_cursor_is_not_known() {
    for any in ["a", "return", "down", "tab", "f2", "ctrl+c"] {
        assert!(!goes(Place::Unknown, &key(any)), "{any}");
    }
}

/// The desktop shows files as well, and is no such window.
#[test]
fn only_a_dialog_that_shows_files_is_one() {
    let desktop = desk::shell();
    assert!(!is_one(desktop) && !is_one(0) && !over(desktop, &[desktop]) && !over(0, &[0]));
}
