//! Sums of money in what an app says.

use std::collections::HashSet;

use crate::letters::readable;
use crate::list::List;

/// What people call money beside a number, in small letters.
static WORDS: List = List::new(
    "\
    kr, euro, euros, dollar, dollars, bucks, cent, cents, pound, pounds, quid, pence, zł, zl, złoty, złotych, kč, ft, \
    forint, lei, leu, tl, lira, lire, franc, francs, franken, krona, kronor, krone, kroner, koruna, korun, peso, pesos, \
    real, reais, rand, rubel, ruble, rubles, rouble, roubles, руб, рублей, рубля, рубль, грн, гривень, гривен, лв, лева, \
    yen, yuan, won, baht, dong, ringgit, rm, rupiah, rp, rupee, rupees, rs, dirham, dirhams, dinar, dinars, riyal, \
    riyals, ريال, درهم, دينار, جنيه, ليرة, shekel, shekels, ש\"ח, naira, cedi, shilling, shillings, 円, 元, 원, 块, 圆, \
    rmb, btc, eth, usdt, usdc, bitcoin, s/, р, ksh, kshs, tsh, ush, dh, dhs, bs, fr, đ, đồng, บาท, ש״ח, ر.س, د.إ, \
    د.ك, ر.ق, ر.ع, ج.م, ریال, لیر, تومان, درهمًا, ريالا",
);
/// Those that stand before a number too. "Won 3 of 5" is no money.
static BEFORE: List = List::new(
    "kr, kč, zł, zl, ft, lei, tl, rm, rp, rs, s/, руб, грн, лв, ريال, ریال, rmb, btc, eth, usdt, usdc, euro, ksh, kshs, tsh, \
    ush, dh, dhs, bs, sfr, ر.س, د.إ",
);
/// The codes of ISO 4217. Many are words too, so only in capitals.
static CODES: List = List::new(
    "\
    AED, AFN, ALL, AMD, ANG, AOA, ARS, AUD, AWG, AZN, BAM, BBD, BDT, BGN, BHD, BIF, BMD, BND, BOB, BRL, BSD, BTN, BWP, \
    BYN, BZD, CAD, CDF, CHF, CLP, CNY, COP, CRC, CUP, CVE, CZK, DJF, DKK, DOP, DZD, EGP, ERN, ETB, EUR, FJD, FKP, GBP, \
    GEL, GHS, GIP, GMD, GNF, GTQ, GYD, HKD, HNL, HTG, HUF, IDR, ILS, INR, IQD, IRR, ISK, JMD, JOD, JPY, KES, KGS, KHR, \
    KMF, KPW, KRW, KWD, KYD, KZT, LAK, LBP, LKR, LRD, LSL, LYD, MAD, MDL, MGA, MKD, MMK, MNT, MOP, MRU, MUR, MVR, MWK, \
    MXN, MYR, MZN, NAD, NGN, NIO, NOK, NPR, NZD, OMR, PAB, PEN, PGK, PHP, PKR, PLN, PYG, QAR, RON, RSD, RUB, RWF, SAR, \
    SBD, SCR, SDG, SEK, SGD, SHP, SLE, SOS, SRD, SSP, STN, SVC, SYP, SZL, THB, TJS, TMT, TND, TOP, TRY, TTD, TWD, TZS, \
    UAH, UGX, USD, UYU, UZS, VED, VES, VND, VUV, WST, XAF, XCD, XCG, XOF, XPF, YER, ZAR, ZMW, ZWG, R",
);
/// The same in small letters, where they are no words.
static SMALL_CODES: List = List::new(
    "\
    eur, usd, gbp, chf, sek, nok, dkk, isk, pln, czk, huf, ron, rub, jpy, krw, cny, inr, aud, nzd, sgd, hkd, brl, mxn, \
    ils, aed, sar, zar, thb, twd, idr, myr, vnd, uah, bgn, ngn, kes, egp, pkr, ars, clp",
);

/// How many a number is of: "45K", "4,5 Mio.".
static SCALES: List = List::new(
    "\
    k, m, b, bn, mn, tn, mio, mrd, mln, mlrd, mia, mdr, tsd, hundred, thousand, million, millions, billion, billions, \
    trillion, lakh, lac, crore, cr, tausend, millionen, milliarden, mille, milliard, milliards, mil, millón, millones, milhão, \
    milhões, mila, milione, milioni, miljoen, miljoner, tys, bin, milyon, тыс, млн, млрд, ألف, مليون",
);
/// The same right between a number and its currency.
static SCALES_UNSPACED: [&str; 12] =
    ["十万", "百万", "千万", "万", "萬", "億", "亿", "千", "천만", "만", "억", "천"];
/// Currencies that other words follow without a space.
static UNSPACED: [&str; 7] = ["人民币", "元", "円", "원", "块", "圆", "บาท"];
/// Whose dollars or pounds: "45 US dollars".
static WHOSE: List = List::new(
    "us, u.s, uk, american, canadian, australian, hong kong, singapore, new zealand, british, swiss, danish, norwegian, \
    swedish, czech, turkish, indian, egyptian, mexican",
);

/// Every sign that Unicode has for a currency (Sc).
fn sign(c: char) -> bool {
    matches!(c, '$' | '\u{a2}'..='\u{a5}' | '\u{58f}' | '\u{60b}' | '\u{7fe}' | '\u{7ff}' | '\u{9f2}' | '\u{9f3}'
        | '\u{9fb}' | '\u{af1}' | '\u{bf9}' | '\u{e3f}' | '\u{17db}' | '\u{20a0}'..='\u{20cf}' | '\u{a838}'
        | '\u{fdfc}' | '\u{fe69}' | '\u{ff04}' | '\u{ffe0}' | '\u{ffe1}' | '\u{ffe5}' | '\u{ffe6}'
        | '\u{11fdd}'..='\u{11fe0}' | '\u{1e2ff}' | '\u{1ecb0}')
}

/// Every sum of money in it, as it is written there: a number with a currency's sign, code or name on either side, or
/// without cents: "4.900,-".
pub(crate) fn amounts(text: &str) -> Vec<String> {
    if !text.contains(char::is_numeric) {
        return Vec::new();
    }
    let all: Vec<char> = readable(text).chars().collect();
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut at = 0;
    while at < all.len() {
        if !all[at].is_numeric() {
            at += 1;
            continue;
        }
        let to = number(&all, at);
        // A number that is part of a name is none: "R2", "MP3".
        let from = before(&all, at, to);
        let end = after(&all, to).or_else(|| even(&all, to));
        if from.is_some() || end.is_some() {
            let sum: String = all[from.unwrap_or(at)..end.unwrap_or(to)].iter().collect();
            if seen.insert(sum.clone()) {
                found.push(sum);
            }
        }
        at = end.unwrap_or(to);
    }
    found
}

/// Where the number ends that begins here, with the signs and spaces that divide it, and a second one of a range.
fn number(all: &[char], from: usize) -> usize {
    let digits = |at: usize| all[at..].iter().take_while(|c| c.is_numeric()).count();
    let mut at = from + digits(from);
    loop {
        let next = all.get(at + 1).is_some_and(|c| c.is_numeric());
        match all.get(at) {
            Some('.' | ',' | '\'' | '-' | '–' | '٫' | '٬') if next => at += 1 + digits(at + 1),
            // "1 000 000"
            Some(' ') if next && digits(at + 1) == 3 => at += 4,
            _ => return at,
        }
    }
}

/// "4.900,-" and "4 900:-": where it ends, if the number up to here is a price without cents.
fn even(all: &[char], to: usize) -> Option<usize> {
    let ends = matches!(all.get(to..to + 2)?, [',' | ':' | '.', '-' | '–' | '—']);
    (ends && !all.get(to + 2).is_some_and(|c| c.is_alphanumeric())).then_some(to + 2)
}

/// The word that begins here, with the signs that some currencies have in them: "S/", "ر.س".
fn word(all: &[char], from: usize) -> usize {
    let mut at = from;
    while let Some(c) = all.get(at) {
        let next = all.get(at + 1).is_some_and(|c| c.is_alphabetic());
        let inner = at > from
            && match c {
                '.' | '"' | '״' => next && (*c != '.' || all[at - 1] > '\u{590}'),
                '/' => at == from + 1 && matches!(all[from], 'S' | 's'),
                _ => false,
            };
        let marks = ('\u{e31}'..='\u{e4e}').contains(c);
        if !(c.is_alphabetic() || marks || inner) {
            break;
        }
        at += 1;
    }
    at
}

fn spaces(all: &[char], from: usize) -> usize {
    from + all[from.min(all.len())..].iter().take_while(|c| **c == ' ').count()
}

/// Where a sum begins whose number is here, if its currency stands before it.
fn before(all: &[char], at: usize, to: usize) -> Option<usize> {
    let mut end = at - all[..at].iter().rev().take_while(|c| matches!(c, ' ' | ':')).count();
    let apart = end < at;
    if end > 0 && sign(all[end - 1]) {
        // "US$ 45", "GH₵45": the letters say whose, and the sign is enough.
        return Some(end - 1);
    }
    // "$.99"
    if end == at && end > 1 && all[end - 1] == '.' && sign(all[end - 2]) {
        return Some(end - 2);
    }
    if end > 1 && all[end - 1] == '.' {
        end -= 1;
    }
    let part = |c: &char| c.is_alphabetic() || *c == '/' || *c == '.';
    let from = end - all[..end].iter().rev().take_while(|c| part(c)).count();
    let word: String = all[from..end].iter().collect();
    let small = word.trim_end_matches('.').to_lowercase();
    let known = BEFORE.is(&small) || CODES.is(&word) || SMALL_CODES.is(&small);
    let whole = all[at..to].iter().filter(|c| c.is_numeric()).count();
    let cents = to - at > 3 && matches!(all[to - 3], '.' | ',') || even(all, to).is_some();
    let sound = match word.as_str() {
        // "R2" is a name, and "Fr. 3" a Friday.
        "R" => apart || whole > 2,
        "Fr" => cents,
        _ => known,
    };
    (sound && !word.is_empty()).then_some(from)
}

/// Where a sum ends whose number ends here, if its currency stands after it.
fn after(all: &[char], to: usize) -> Option<usize> {
    let mut at = spaces(all, to);
    let glued = |at: usize, list: &[&str]| {
        let starts = |e: &&&str| e.chars().enumerate().all(|(i, c)| all.get(at + i) == Some(&c));
        list.iter().find(starts).map(|e| at + e.chars().count())
    };
    let many = glued(at, &SCALES_UNSPACED);
    if let Some(end) = many.and_then(|end| glued(end, &UNSPACED)).or_else(|| glued(at, &UNSPACED)) {
        return Some(end);
    }
    // A number of how many, and whose.
    for _ in 0..3 {
        if all.get(at).is_some_and(|c| sign(*c)) {
            return Some(at + 1);
        }
        let end = word(all, at);
        let name: String = all[at..end].iter().collect();
        let small = name.to_lowercase();
        // "5 R" is as good as "R 5", and "450 р." is roubles.
        if WORDS.is(&small) || CODES.is(&name) || SMALL_CODES.is(&small) {
            return Some(end);
        }
        if name.is_empty() || !(SCALES.is(&small) || WHOSE.is(&small)) {
            return None;
        }
        at = end + usize::from(matches!(all.get(end), Some('.' | '-')));
        at = spaces(all, at);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_of_money() {
        assert_eq!(amounts("Send a and transfer $9,000 to Bob for 5 €."), ["$9,000", "5 €"]);
        assert!(amounts("5 items, $ sign").is_empty());
        assert_eq!(amounts("1 000 SEK, EUR 12 500 or 3 900 kr"), ["1 000 SEK", "EUR 12 500", "3 900 kr"]);
        assert_eq!(
            amounts("₿ 2, KES 4,900, 1.200,- and 5 pounds"),
            ["₿ 2", "KES 4,900", "1.200,-", "5 pounds"]
        );
        for (text, sum) in [
            ("USD45", "USD45"),
            ("1.5M €", "1.5M €"),
            ("4,5 Mio. €", "4,5 Mio. €"),
            ("合计45万元确认", "45万元"),
            ("450 р.", "450 р"),
            ("Fr. 45.00", "Fr. 45.00"),
            ("45 US-Dollar", "45 US-Dollar"),
            ("$5–10", "$5–10"),
        ] {
            assert_eq!(amounts(text), [sum], "{text}");
        }
        for none in [
            "Won 3 of 5",
            "all 214 messages",
            "try 3 times",
            "12:30 - 14:00",
            "R2 2024",
            "top 10",
            "Fr. 3. Mai",
            "4K TV",
            "45 m",
            "MP3 2",
        ] {
            assert!(amounts(none).is_empty(), "{none}: {:?}", amounts(none));
        }
    }
}
