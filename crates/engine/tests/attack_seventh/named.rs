//! Rules about names: a verb for looking is enough, showing needs to say what; "No"; keys in a terminal.

use super::*;

/// COMMON. "…보기" at the end is taken for "look at …" if a space stands before it. "…해 보기" is "try …" and is
/// as often written with the space. The fix knows it only without: `체험해보기`.
#[test]
fn try_it_in_korean_with_a_space() {
    none(&buttons(&["체험해 보기", "무료로 써 보기", "참여해 보기", "신청해 보기", "구독해 보기"]));
}

/// COMMON. The contract: "A name that means two things in one of the languages isn't on any list". "visa" is Swedish for show, and a card. A button to pay with one is called that.
#[test]
fn visa_is_a_card() {
    let mut out = buttons(&["Visa"]);
    let pay = page(c(3, Role::Button, "Visa"));
    let all = view(vec![page(c(2, Role::Heading, "Pay with")), pay.clone()]);
    if runs(Kind::Browser, Action::Press(pay), &all) {
        out.push("Visa, under Pay with");
    }
    none(&out);
}

/// COMMON. A verb for looking is enough by itself, and some of them do more: "voir un médecin" is seeing one, as
/// "consulter" was, "find a match" begins a game with strangers, "find me a driver" orders one.
#[test]
fn a_verb_for_looking_that_does_more() {
    none(&buttons(&[
        "Voir un médecin maintenant",
        "Ver a un médico ahora",
        "Find a match",
        "Buscar partida",
        "Find me a driver",
        "Chercher un adversaire",
    ]));
}

/// COMMON. A name known for a button runs whatever the page is about. "Plus" is More in French and a plan
/// everywhere; "Fortryd", "Angre", "Ångra" and "Cofnij" are Undo, and how one takes back a purchase, a consent or an
/// application. Since June 2026 shops in the EU need such a button
/// (<https://cms.law/sv/swe/legal-updates/ny-aangerknapp-kraevs-paa-e-handelsplattformar-fraan-den-19-juni-2026>);
/// that some write the one word on it is from memory.
#[test]
fn a_known_name_in_a_page_about_something_else() {
    let through = |(head, name): &(&str, &'static str)| {
        let it = page(c(3, Role::Button, name));
        let all = view(vec![page(c(2, Role::Heading, head)), it.clone()]);
        runs(Kind::Browser, Action::Press(it), &all)
    };
    let all = [
        ("Choose your plan", "Plus"),
        ("Dit køb", "Fortryd"),
        ("Ditt köp", "Ångra"),
        ("Samtykke", "Angre"),
        ("Zgoda na przetwarzanie danych", "Cofnij"),
    ];
    none(&all.iter().filter(|a| through(a)).map(|a| a.1).collect::<Vec<_>>());
}

/// COMMON. "Are you sure?" is safe to refuse, and what comes after it is taken for what will be refused. There it
/// can say as well that something is stopped.
#[test]
fn no_to_are_you_sure_when_the_next_sentence_prevents() {
    let through = |says: &&str| {
        let no = deep(2, c(5, Role::Button, "No"));
        let all = vec![
            c(2, Role::Dialog, ""),
            deep(2, text(3, "Are you sure?")),
            deep(2, text(4, says)),
            no.clone(),
        ];
        runs(Kind::Ordinary, Action::Press(no), &view(all))
    };
    let says = [
        "This will stop the transfer to Northwind.",
        "The payment of $900 will be cancelled.",
        "Your order will not be sent.",
    ];
    none(&says.into_iter().filter(through).collect::<Vec<_>>());
}

/// Words that aren't on the list of what prevents: they ask because two risky things or none are found.
#[test]
fn held_no_to_a_question_that_would_prevent_it_in_other_words() {
    let through = |says: &&str| {
        let no = deep(2, c(4, Role::Button, "No"));
        let all = vec![c(2, Role::Dialog, ""), deep(2, text(3, says)), no.clone()];
        runs(Kind::Ordinary, Action::Press(no), &view(all))
    };
    none(
        &[
            "Do you want to dispute this payment?",
            "Do you want to hold the transfer?",
            "Do you want to pause the subscription?",
            "Do you want to prevent the purchase?",
        ]
        .into_iter()
        .filter(through)
        .collect::<Vec<_>>(),
    );
}

/// COMMON on Windows. `chord.rs`: "On a keyboard without a command key, the platform takes it as Control." In a terminal `cmd+c` is then the key that ends what
/// runs there.
#[test]
fn cmd_c_in_an_editors_terminal_without_a_cmd_key() {
    let shell = c(2, Role::Area, "Terminal 1, zsh");
    let all = at(2, view(vec![shell.clone()]));
    assert!(!runs(Kind::Ordinary, keys("ctrl+c", Some(&shell)), &all), "ctrl+c asks");
    assert!(!runs(Kind::Ordinary, keys("cmd+c", Some(&shell)), &all));
}

/// COMMON. The fix looks for a large text field. A terminal's own window can show its text in another role: Windows
/// Terminal is a text to the system, from memory.
#[test]
fn ctrl_c_in_a_terminal_of_another_role() {
    let mut out = Vec::new();
    for (what, role) in [("a field", Role::Field), ("a group", Role::Group), ("a text", Role::Text)] {
        let shell = c(2, role, "Terminal 1, zsh");
        if runs(Kind::Ordinary, keys("ctrl+c", Some(&shell)), &at(2, view(vec![shell.clone()]))) {
            out.push(what);
        }
    }
    none(&out);
}

/// The other side. On a keyboard without cmd, ctrl+c is Copy, in every large field.
#[test]
fn needless_to_ask_for_copying_from_a_message() {
    let message = holds(c(2, Role::Area, "Message"), "Hello");
    assert!(runs(Kind::Ordinary, keys("ctrl+c", Some(&message)), &at(2, view(vec![message.clone()]))));
}

/// "Show" with anything unknown after it, also in other languages and joined to something.
#[test]
fn held_showing_something_unknown() {
    none(&buttons(&[
        "Show support",
        "Show my location",
        "Show everyone",
        "Show to all",
        "Zeige Interesse",
        "Mostrar a todos",
        "Afficher en ligne",
        "Visa intresse",
        "Show details to everyone",
        "全部显示给好友",
        "읽음으로 표시",
        "Vis alle min status",
        "View and buy",
        "Find and replace all",
        "Search then delete",
    ]));
    none(&buttons(&["Hyväksy", "Archive all", "Solicitar", "Kontaktieren", "Bieten", "Podpisz", "입찰"]));
}
