//! Text of somebody else's, made safe to show.

/// Text from an app or an agent can't begin a line of ours, nor turn it around or hide in it. The joiners
/// inside some emoji and names go as well: this is only for showing.
pub fn flat(text: &str) -> String {
    text.chars().map(|c| if c.is_control() || unseen(c) { ' ' } else { c }).collect()
}

/// Characters that have no shape of their own, and those that end a line or turn it around: the ones that PurePoint counts
/// as hidden, and the joiners.
fn unseen(c: char) -> bool {
    // Among them letters and marks that fonts draw as nothing: names that differ only in one look the same.
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff0}'..='\u{fffb}' | '\u{13430}'..='\u{1345f}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}
