//! What a yes to one button is kept for. "Always": together with everything filled in, chosen and selected around it
//! and with what its window says it is about. Whatever of that is another, asks again. "For this job": whatever is
//! filled in, in a window of the same name.

use crate::choosing::called;
use crate::draft::other;
use crate::hands::App;
use crate::letters::{readable, spaced};
use crate::list::{List, distinct};
use crate::names;
use crate::risk::blank;
use crate::view::{Control, Id, Role, Tick, View};

/// Words in the name of what can hold a secret besides a password: the number of a card or an account, a code, a token.
static SECRETS: List = List::new(
    "\
    code, codes, kod, kode, kody, código, codice, koodi, kodu, код, رمز, קוד, कोड, token, tokens, jeton, otp, 2fa, tan, \
    pin, cvv, cvc, cvn, csc, cvv2, cvc2, secret, secrets, geheimnis, secreto, segredo, segreto, geheim, секрет, key, keys, \
    schlüssel, clé, clave, chave, chiave, sleutel, nyckel, nøkkel, nøgle, klucz, anahtar, ключ, recovery phrase, seed phrase, \
    card number, card no, credit card, debit card, numéro de carte, carte bancaire, carte de crédit, número de tarjeta, \
    tarjeta de crédito, número do cartão, cartão de crédito, numero di carta, numero della carta, carta di credito, \
    numer karty, kart numarası, номер карты, رقم البطاقة, מספר כרטיס, कार्ड नंबर, account number, iban, ssn, social security",
);
/// The same within a word, or without spaces.
static SECRETS_WITHIN: List = List::new(
    "\
    kartennummer, kreditkarte, kaartnummer, kortnummer, kreditkort, cardnumber, scode, skod, kontonummer, rekeningnummer, \
    schlüssel, 验证码, 驗證碼, 安全码, 安全碼, 卡号, 卡號, 密钥, 密鑰, 令牌, 認証コード, 確認コード, セキュリティコード, カード番号, \
    トークン, 인증번호, 보안코드, 카드번호, 카드 번호, 토큰, รหัส, หมายเลขบัตร",
);

/// Whether it can hold a secret, though it may show it: what a rule says is kept, and shown in a list. A field without a
/// name goes by the words right before it.
fn secret(c: &Control, view: &View) -> bool {
    let holds = c.role.writes() || !blank(&c.value);
    let name = if c.role.writes() { called(c, view) } else { Some(&*c.label) };
    let named = |name: &str| {
        let words = spaced(&readable(name));
        names::password(name) || SECRETS.has(&words) || SECRETS_WITHIN.holds(&words)
    };
    c.secure || holds && name.is_some_and(named)
}

/// What a rule for one button can be for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Habit {
    /// With all that is around it. Nothing where there is a secret.
    pub(crate) exactly: Option<Vec<String>>,
    /// Whatever is filled in.
    pub(crate) anyhow: Vec<String>,
    /// Whether it makes what is filled in there, so that anything else would be another thing.
    pub(crate) makes: bool,
}

impl Habit {
    /// The same in a list of this name.
    pub(crate) fn listed(mut self, name: &str) -> Habit {
        self.exactly.iter_mut().chain([&mut self.anyhow]).for_each(|h| h.insert(1, name.to_owned()));
        self
    }
}

/// What to keep. Nothing if it can't be told whether it would be the same: not all of the
/// window could be read, or something else there has the same name: "Add" stands
/// beside each guest. `what` names the thing itself, `itself` is the control
/// whose state is in there already.
pub(crate) fn habit(
    app: &App,
    view: &View,
    around: &[Control],
    itself: Option<Id>,
    what: Vec<String>,
) -> Option<Habit> {
    let this = around.iter().find(|c| Some(c.id) == itself);
    let twin = |c: &Control| {
        this.is_some_and(|t| c.id != t.id && (c.role, &c.label, c.of) == (t.role, &t.label, t.of))
    };
    if view.partial() || around.iter().any(twin) {
        return None;
    }
    // A menu's item is done to whatever has the cursor.
    let marked = |c: &Control| match itself {
        Some(id) if c.id == id => ", this one",
        None if view.focus == Some(c.id) => ", with the cursor",
        _ => "",
    };
    // What is selected behind a dialog is what the dialog is about.
    let behind = view.controls.iter().filter(|c| c.selected && c.role == Role::Row && !around.contains(c));
    // In the order it stands there, so that each thing is under its own heading and in its own list.
    let all = around.iter().chain(behind).filter(|c| c.of.is_none());
    let all = all.filter_map(|c| Some(format!("{}{}", stands(c, !marked(c).is_empty())?, marked(c))));
    // Whose pages it is about: the same button is another one on another site.
    let itself = this.and_then(|c| c.place.told()).map(|on| format!("itself {on}"));
    let on = around.iter().flat_map(|c| c.place.sites()).map(|site| format!("on {site}"));
    let sites = distinct(itself.into_iter().chain(on));
    let window = around.first().filter(|w| matches!(w.role, Role::Window | Role::Dialog));
    let window = window.map(|w| format!("in {}", w.label));
    let whatever = [app.key.clone(), "whatever is filled in".to_owned()];
    let anyhow = whatever.into_iter().chain(window).chain(what.iter().cloned()).collect();
    let exactly = [app.key.clone()].into_iter().chain(sites).chain(what).chain(all).collect();
    let exactly = Some(exactly).filter(|_| !around.iter().any(|c| secret(c, view)));
    Some(Habit { exactly, anyhow, makes: false })
}

/// One thing in the window with its role, its name, what it holds and its state. Nothing for what every window has.
fn stands(c: &Control, marked: bool) -> Option<String> {
    let value = Some(&c.value).filter(|v| !v.trim().is_empty() && **v != c.label);
    let holds = c.role.writes() || c.role.counts() || c.role.unfolds() || c.tick.is_some();
    let named = match c.role {
        Role::Button | Role::Link => other(c),
        Role::Tab | Role::Disclosure => false,
        _ => !c.label.trim().is_empty(),
    };
    if !(marked || holds || c.selected || named || value.is_some()) {
        return None;
    }
    // Its own sign for quotes is written twice, so that nothing in it passes for the end.
    let quoted = |s: &str| format!("“{}”", s.replace('”', "””"));
    let mut all = format!("{} {}", c.role.word(), quoted(&c.label));
    if c.label.is_empty() && value.is_some() {
        all = c.role.word().to_owned();
    }
    all.extend(value.map(|v| format!(" {}", quoted(v))));
    all += match c.tick {
        Some(Tick::On) => " on",
        Some(Tick::Off) => " off",
        Some(Tick::Mixed) => " partly on",
        None => "",
    };
    all += if c.selected { " selected" } else { "" };
    Some(all)
}
