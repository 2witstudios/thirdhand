//! What the person is asked before something is done: what it is about, and all that it changes. A client that can show
//! a plan gets it as one card with a line for each change, and one yes for all of them. Any other gets the same in parts
//! of 300 characters, each with a yes of its own.

/// Something to say: a sentence, or the beginning of one that ends with a list.
#[derive(Clone, Debug)]
pub(crate) enum Say {
    /// Whole, and short enough to fit into any part.
    Line(String),
    /// Goes on in the next sentence, or in the next part, when it is long.
    List(String, Vec<String>),
    /// A list of changes that each stand for themselves: in a plan each has a line of its own.
    Each(String, Vec<String>),
    /// Changes that are told together, and each of them in its own words for a plan.
    Many(Vec<Say>, Vec<String>),
    /// The same with what each will be. The second says that, and the first is for when all of them are too much.
    /// Last, where they can be read then.
    Valued(Vec<Say>, Vec<(String, Vec<Say>)>, String),
}

pub(crate) fn line(text: impl Into<String>) -> Say {
    Say::Line(text.into())
}

/// Changes of one kind, or nothing if there are none.
pub(crate) fn each(what: impl Into<String>, all: Vec<String>) -> Option<Say> {
    (!all.is_empty()).then(|| Say::Each(what.into(), all))
}

/// A list, or nothing if it is empty.
pub(crate) fn list(what: impl Into<String>, all: Vec<String>) -> Option<Say> {
    (!all.is_empty()).then(|| Say::List(what.into(), all))
}

/// What a question says.
#[derive(Clone, Debug)]
pub struct Asked {
    about: String,
    said: Vec<Say>,
    /// Whether everything said has a part of its own.
    apart: bool,
}

impl Asked {
    /// What it is about, then what there is to say, the heaviest first.
    pub(crate) fn new(about: String, said: Vec<Say>) -> Asked {
        Asked { about, said, apart: false }
    }

    /// The same, and nothing stands next to something else.
    pub(crate) fn apart(about: String, said: Vec<Say>) -> Asked {
        Asked { about, said, apart: true }
    }

    /// One question, or its parts. All of them are asked before anything is done.
    pub fn parts(&self) -> Vec<String> {
        let said = self.together();
        if self.apart {
            let each = said.iter().flat_map(|one| packed(&[one], asking::LONGEST_QUESTION));
            return numbered(&self.about, &each.collect::<Vec<_>>());
        }
        question(&self.about, &said)
    }

    /// What a card is about, and its lines: one for each change. When those are too many, changes of one kind share a
    /// line. When what the texts will be is too long, the card says so. Each change is named in all of them. Nothing
    /// when that is too much as well.
    pub fn plan(&self) -> Option<(&str, Vec<String>)> {
        let ways = [(true, false), (true, true), (false, false), (false, true)];
        let lines = ways.into_iter().map(|(values, shared)| self.lines(values, shared));
        Some((&self.about, lines.into_iter().find(|l| asking::plan_fits(l))?))
    }

    fn lines(&self, values: bool, shared: bool) -> Vec<String> {
        let mut all = Vec::new();
        let mut elsewhere = !values;
        for one in &self.said {
            let each: Vec<String> = match one {
                Say::Each(what, all) if !shared => all.iter().map(|item| format!("{what} {item}.")).collect(),
                Say::Many(_, lines) => lines.clone(),
                Say::Valued(_, texts, _) if values => {
                    let lines =
                        |t: &(_, Vec<Say>)| packed(&t.1.iter().collect::<Vec<_>>(), asking::LONGEST_QUESTION);
                    texts.iter().flat_map(lines).collect()
                }
                Say::Valued(_, texts, file) => {
                    if std::mem::take(&mut elsewhere) {
                        all.push(format!("The new texts are too long to show here. Read them in {file}."));
                    }
                    texts.iter().map(|(name, _)| name.clone()).collect()
                }
                other => packed(&[other], asking::LONGEST_QUESTION),
            };
            if shared && matches!(one, Say::Many(..) | Say::Valued(..)) {
                let each: Vec<Say> = each.into_iter().map(line).collect();
                all.extend(packed(&each.iter().collect::<Vec<_>>(), asking::LONGEST_QUESTION));
            } else {
                all.extend(each);
            }
        }
        all
    }

    /// With the changes that are told together told so.
    fn together(&self) -> Vec<&Say> {
        let mut all = Vec::new();
        for one in &self.said {
            match one {
                Say::Many(short, _) | Say::Valued(short, ..) => all.extend(short),
                other => all.push(other),
            }
        }
        all
    }
}

/// One question, or its parts.
fn question(about: &str, said: &[&Say]) -> Vec<String> {
    let long = |text: &str| text.chars().count();
    let all: Vec<String> = said
        .iter()
        .map(|s| match s {
            Say::Line(text) => text.clone(),
            Say::List(what, all) | Say::Each(what, all) => format!("{what} {}.", all.join(", ")),
            Say::Many(..) | Say::Valued(..) => String::new(),
        })
        .collect();
    let whole = format!("{about} {}", all.join(" "));
    if long(&whole) <= asking::LONGEST_QUESTION {
        return vec![whole.trim_end().to_owned()];
    }
    let room = asking::LONGEST_QUESTION.saturating_sub(long(about) + " (10 of 99) ".len());
    numbered(about, &packed(said, room))
}

/// As few texts of at most `room` characters as hold all of it. A long list goes on in the next one.
fn packed(said: &[&Say], room: usize) -> Vec<String> {
    let long = |text: &str| text.chars().count();
    let mut parts = vec![String::new()];
    // Puts it at the end of the last part, or into a new one.
    let mut put = |between: &str, text: &str, after: usize, anew: &str| {
        if let Some(part) = parts.last_mut() {
            let between = if part.is_empty() { "" } else { between };
            if part.is_empty() || long(part) + between.len() + long(text) + after <= room {
                *part += &format!("{between}{text}");
                return;
            }
            if between == ", " {
                part.push('.');
            }
        }
        parts.push(format!("{anew}{text}"));
    };
    for one in said {
        match one {
            Say::Line(text) => put(" ", text, 0, ""),
            Say::Many(..) | Say::Valued(..) => {}
            Say::List(what, all) | Say::Each(what, all) => {
                for (n, item) in all.iter().enumerate() {
                    let end = if n + 1 == all.len() { "." } else { "" };
                    let (text, between) = if n == 0 {
                        (format!("{what} {item}{end}"), " ")
                    } else {
                        (format!("{item}{end}"), ", ")
                    };
                    put(between, &text, 1, &if n == 0 { String::new() } else { format!("{what} ") });
                }
            }
        }
    }
    parts
}

/// These parts and no others.
fn numbered(about: &str, parts: &[String]) -> Vec<String> {
    let all = parts.len();
    parts.iter().enumerate().map(|(n, part)| format!("{about} ({} of {all}) {part}", n + 1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::Secrets;
    use crate::words::Quotes;

    #[test]
    fn nothing_is_too_long_to_be_asked_and_nothing_is_left_out() {
        let odd = "″".repeat(300);
        let quotes = Quotes::of(&Secrets::default());
        let (about, mut said) =
            quotes.about_app(&odd, &"x".repeat(155), |app| format!("Submit {app} to App Review?"));
        said.extend(quotes.named(&odd, "The group:", |n| format!("Give build 57 to TestFlight group {n}.")));
        let many: Vec<String> = (0..200).map(|n| format!("item{n}")).collect();
        said.extend(list("Of these:", many.clone()));
        let asked = Asked::new(about, said).parts();
        assert!(
            asked.len() > 9 && asked.iter().all(|q| asking::Question::new(q, "x").is_some()),
            "{asked:?}"
        );
        let asked = asked.concat();
        assert_eq!(asked.matches("<U+2033>").count(), 600);
        assert!(many.iter().all(|m| asked.contains(m.as_str())));
    }

    /// As many as fit have a line each. More share one, and what no card holds is asked in parts.
    #[test]
    fn a_plan_has_a_line_for_each_change_or_shares_them() {
        let asked = |n: usize| {
            let countries = (0..n).map(|n| format!("C{n:03}")).collect();
            let said =
                [line("It is offered everywhere."), Say::Each("Newly offered in".to_owned(), countries)];
            Asked::new("Change it?".to_owned(), said.to_vec())
        };
        let all_in =
            |lines: &[String], n: usize| (0..n).all(|n| lines.concat().contains(&format!("C{n:03}")));
        let ninety_nine = asked(99);
        let (about, lines) = ninety_nine.plan().unwrap();
        assert_eq!((about, lines.len()), ("Change it?", 100));
        assert_eq!(lines[1], "Newly offered in C000.");
        let hundred = asked(100);
        let (_, lines) = hundred.plan().unwrap();
        assert!(lines.len() < 5 && all_in(&lines, 100), "{lines:?}");
        assert!(lines[1..].iter().all(|l| l.starts_with("Newly offered in C")), "{lines:?}");
        assert!(asked(5000).plan().is_none());
        assert!(all_in(&asked(5000).parts(), 5000));
    }

    /// Texts are counted in parts. On a card they aren't, also when they share its lines.
    #[test]
    fn changes_that_share_a_line_are_still_named() {
        let texts: Vec<String> = (0..300).map(|n| format!("Fill the empty text {n:03}.")).collect();
        let said = vec![Say::Many(vec![line("Fill 300 texts.")], texts.clone())];
        let asked = Asked::new("Fill it in?".to_owned(), said);
        let (_, lines) = asked.plan().unwrap();
        assert!(lines.len() <= 100 && lines.iter().all(|l| l.chars().count() <= 300), "{lines:?}");
        assert_eq!(lines.join(" "), texts.join(" "));
        assert_eq!(asked.parts(), ["Fill it in? Fill 300 texts."]);
    }

    /// What the texts will be goes first when a card is too full, and the card says that it isn't there.
    #[test]
    fn values_that_dont_fit_are_said_to_be_missing() {
        let asked = |n: usize| {
            let text = |n: usize| {
                let name = format!("Fill the empty text {n:03}");
                (format!("{name}."), vec![line(format!("{name} with \"{}\".", "x".repeat(90)))])
            };
            Asked::new(
                "Fill it in?".to_owned(),
                vec![Say::Valued(
                    vec![line("Fill texts.")],
                    (0..n).map(text).collect(),
                    "\"brief.toml\"".to_owned(),
                )],
            )
        };
        let few = asked(60);
        let (_, lines) = few.plan().unwrap();
        assert!(lines.len() == 60 && lines.iter().all(|l| l.contains("xxx")), "{lines:?}");
        for n in [80, 200] {
            let many = asked(n);
            let (_, lines) = many.plan().unwrap();
            assert_eq!(lines[0], "The new texts are too long to show here. Read them in \"brief.toml\".");
            let all = lines.concat();
            assert!(
                (0..n).all(|n| all.contains(&format!("text {n:03}."))) && !all.contains("xxx"),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn what_stands_apart_does_so_everywhere() {
        let asked = Asked::apart("Build it?".to_owned(), vec![line("One."), line("Two.")]);
        assert_eq!(asked.parts(), ["Build it? (1 of 2) One.", "Build it? (2 of 2) Two."]);
        assert_eq!(asked.plan().unwrap().1, ["One.", "Two."]);
    }
}
