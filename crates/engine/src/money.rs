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
    rmb, btc, eth, usdt, usdc, bitcoin, s/, r$, us$",
);
/// Those that stand before a number too. "Won 3 of 5" is no money.
static BEFORE: List = List::new(
    "kr, kč, zł, zl, ft, lei, tl, rm, rp, rs, s/, r$, us$, руб, грн, лв, ريال, rmb, btc, eth, usdt, usdc, euro",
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

/// Every sign that Unicode has for a currency (Sc).
fn sign(c: char) -> bool {
    matches!(c, '$' | '\u{a2}'..='\u{a5}' | '\u{58f}' | '\u{60b}' | '\u{7fe}' | '\u{7ff}' | '\u{9f2}' | '\u{9f3}'
        | '\u{9fb}' | '\u{af1}' | '\u{bf9}' | '\u{e3f}' | '\u{17db}' | '\u{20a0}'..='\u{20cf}' | '\u{a838}'
        | '\u{fdfc}' | '\u{fe69}' | '\u{ff04}' | '\u{ffe0}' | '\u{ffe1}' | '\u{ffe5}' | '\u{ffe6}'
        | '\u{11fdd}'..='\u{11fe0}' | '\u{1e2ff}' | '\u{1ecb0}')
}

/// "4.900,-" and "4 900:-": a price without cents, whatever the money is.
fn even(word: &str) -> bool {
    [",-", ",–", ",—", ":-", ":–", ".-", ".–"].iter().any(|end| word.strip_suffix(end).is_some_and(number))
}

fn number(word: &str) -> bool {
    word.starts_with(|c: char| c.is_numeric()) && !word.contains(char::is_alphabetic)
}

/// Every sum of money in it, as it is written there.
pub(crate) fn amounts(text: &str) -> Vec<String> {
    if !text.contains(char::is_numeric) {
        return Vec::new();
    }
    let clear = readable(text);
    let all: Vec<char> = clear.chars().collect();
    let number = |c: char| c.is_numeric() || ".,' -–—:".contains(c);
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |sum: String| {
        if seen.insert(sum.clone()) {
            found.push(sum);
        }
    };
    for (at, _) in all.iter().enumerate().filter(|(_, c)| sign(**c)) {
        let before = all[..at].iter().rev().take_while(|c| number(**c)).count();
        let after = all[at + 1..].iter().take_while(|c| number(**c)).count();
        // "5 €" and "$5", and in "from 3 to $5" the 5.
        let has = |s: &[char]| s.iter().any(|c| c.is_numeric());
        let sum: String = if has(&all[at + 1..=at + after]) {
            all[at..=at + after].iter().collect()
        } else if has(&all[at - before..at]) {
            all[at - before..=at].iter().collect()
        } else {
            continue;
        };
        add(sum.trim_matches([' ', '.', ',', '\'', ':', '-', '–', '—']).to_owned());
    }
    worded_sums(&clear).into_iter().for_each(add);
    found
}

/// "900 kr", "EUR 40": a number with a currency's name beside it.
fn worded_sums(clear: &str) -> Vec<String> {
    let written: Vec<&str> = clear.split_whitespace().collect();
    let words: Vec<&str> =
        written.iter().map(|w| w.trim_matches(['(', ')', ';']).trim_end_matches([':', ','])).collect();
    let among = |w: &str, words: &List| {
        let bare = w.trim_end_matches('.');
        let small = bare.to_lowercase();
        words.is(&small) || CODES.is(bare) || SMALL_CODES.is(&small)
    };
    let currency = |w: &str| among(w, &WORDS);
    // "1 000 000 SEK": what a space divides is one number.
    let three = |w: &str| w.len() >= 3 && w.as_bytes()[..3].iter().all(u8::is_ascii_digit);
    let mut sums = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let end = word.find(char::is_alphabetic).unwrap_or(word.len());
        if number(&word[..end]) && currency(&word[end..]) {
            sums.push((*word).to_owned());
        }
        if even(word) {
            let from =
                (0..at).rev().take_while(|i| number(words[*i]) && three(words[i + 1])).last().unwrap_or(at);
            sums.push(words[from..=at].join(" "));
        }
        if !currency(word) {
            continue;
        }
        let mut from = at;
        // In "2, KES 40" the 2 is something else.
        let next = among(word, &BEFORE) && words.get(at + 1).is_some_and(|w| number(w));
        let apart = next && at > 0 && written[at - 1].ends_with([',', ':', ';']);
        while !apart && from > 0 && number(words[from - 1]) && (from == at || three(words[from])) {
            from -= 1;
        }
        let mut to = at + 1;
        while among(word, &BEFORE)
            && to < words.len()
            && number(words[to])
            && (to == at + 1 || three(words[to]))
        {
            to += 1;
        }
        if from < at {
            sums.push(words[from..=at].join(" "));
        } else if to > at + 1 {
            sums.push(words[at..to].join(" "));
        }
    }
    sums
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
        for none in ["Won 3 of 5", "all 214 messages", "try 3 times", "12:30 - 14:00", "R2 2024", "top 10"] {
            assert!(amounts(none).is_empty(), "{none}: {:?}", amounts(none));
        }
    }
}
