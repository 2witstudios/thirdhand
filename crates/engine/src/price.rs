//! What a sum of money in a window has to do with one of its controls. A price is mostly of what is for sale: it says
//! what using a control costs only where the two belong together.

use crate::draft::{NEAR, SMALL};
use crate::letters::{readable, spaced};
use crate::list::List;
use crate::money::amounts;
use crate::says::{question, risks, sentence};
use crate::view::{Control, Role, View};

/// Words beside a sum that somebody has to pay, wherever it stands.
static OWED: List = List::new(
    "\
    total, subtotal, grand total, order total, amount, amount due, balance due, due, due today, due now, to pay, you pay, \
    summe, gesamt, gesamtsumme, gesamtbetrag, betrag, zu zahlen, fällig, montant, à payer, total général, importe, \
    a pagar, valor, totale, importo, da pagare, totaal, bedrag, te betalen, totalt, att betala, summa, i alt, at betale, \
    beløp, å betale, razem, suma, do zapłaty, kwota, toplam, tutar, ödenecek, итого, всего, к оплате, сумма, \
    المجموع, الإجمالي, المبلغ, סך הכל",
);
static OWED_UNSPACED: List =
    List::new("合计, 合計, 总计, 總計, 总额, 應付, 应付, 实付, お支払い, 합계, 총액, 결제 금액, รวม");

/// Where a control belongs: the innermost row, group or dialog around it that has more in it than buttons, or a small
/// window of an app's own. Nothing for one that only stands on a page or in a large window.
pub(crate) fn part<'v>(view: &'v View, around: &'v [Control], c: &Control) -> &'v [Control] {
    let Some(at) = view.controls.iter().position(|o| o.id == c.id) else {
        return if around.len() <= SMALL && !around.iter().any(Control::in_page) { around } else { &[] };
    };
    let mut depth = view.controls[at].depth;
    for from in (0..at).rev() {
        let o = &view.controls[from];
        if o.depth >= depth {
            continue;
        }
        depth = o.depth;
        let inner = view.controls[from + 1..].iter().take_while(|i| i.depth > o.depth).count();
        let all = &view.controls[from..=from + inner];
        let more = |i: &Control| i.id != c.id && !matches!(i.role, Role::Button | Role::Link) && i.speaks();
        match o.role {
            Role::Page => break,
            Role::Window if all.len() > SMALL || all.iter().any(Control::in_page) => break,
            Role::Window | Role::Dialog => return all,
            Role::Row => return all,
            Role::Group if all[1..].iter().any(more) => return all,
            _ => {}
        }
    }
    &[]
}

/// The sums that belong to one control.
pub(crate) struct Prices<'v> {
    part: &'v [Control],
    /// Whether what is owed anywhere there counts: for a name that agrees or isn't known, in a window of an app's own.
    owed: bool,
}

impl<'v> Prices<'v> {
    pub(crate) fn of(view: &'v View, around: &'v [Control], c: &Control, agrees: bool) -> Prices<'v> {
        Prices { part: part(view, around, c), owed: agrees || !around.iter().any(Control::in_page) }
    }

    /// Whether a text says what it costs to use the control.
    pub(crate) fn cost(&self, text: &str) -> bool {
        if amounts(text).is_empty() {
            return false;
        }
        let own = || self.part.iter().any(|c| c.label == text || c.value == text);
        own() || question(text) || sentence(text) && !risks(text).is_empty() || self.owed && owed(text)
    }
}

/// Whether a text speaks of a sum that is to be paid.
pub(crate) fn owed(text: &str) -> bool {
    let words = spaced(&readable(text));
    OWED.has(&words) || OWED_UNSPACED.holds(&words)
}

/// The sums in a window that a step may be about, though they don't stand on what it uses: what is owed there, also in a
/// table, and beside a button that sends something whatever stands close to it.
pub(crate) fn owing(around: &[Control], at: usize, sends: bool) -> Vec<&Control> {
    let has = |c: &Control| {
        !c.secure && !c.role.writes() && [&c.label, &c.value].iter().any(|t| !amounts(t).is_empty())
    };
    let says = |c: &Control| owed(&c.label) || owed(&c.value);
    let one = |(i, c): &(usize, &Control)| {
        // "Total" and "$49" can be two texts, one after the other.
        let named = i
            .checked_sub(1)
            .and_then(|b| around.get(b))
            .is_some_and(|b| !b.role.acts() && !has(b) && says(b));
        has(c) && (says(c) || named || sends && c.role != Role::Row && i.abs_diff(at) <= NEAR)
    };
    around.iter().enumerate().filter(one).map(|(_, c)| c).collect()
}
