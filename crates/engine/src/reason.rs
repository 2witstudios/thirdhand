//! What a name says of a step that is on no list of deeds, told to the person as a reason. A question without one reads as
//! if the step were harmless. It changes no rule: the step stays one that isn't known.

use crate::letters::{readable, spaced};
use crate::list::List;
use crate::names;
use crate::own::uploads;

/// What begins a name that agrees to something, besides the names that do nothing else.
static ACCEPTS: List = List::new(
    "\
    accept, agree, i accept, i agree, i consent, consent, yes i agree, allow, approve, akzeptieren, alle akzeptieren, annehmen, \
    alle annehmen, zustimmen, ich stimme zu, erlauben, accepter, tout accepter, j'accepte, j accepte, autoriser, aceptar, \
    acepto, permitir, aceitar, aceito, accetta, accetto, consenti, accepteren, alles accepteren, akkoord, toestaan, acceptera, \
    godkänn, accepter alle, tillad, godta, tillat, akceptuj, zaakceptuj, zgadzam się, kabul et, tümünü kabul et, принять, согласен, \
    согласна, разрешить, موافق, قبول, אישור, स्वीकार करें, chấp nhận, đồng ý, terima, setuju",
);
/// The same in languages without spaces, as whole names: "不同意" refuses.
static ACCEPTS_WHOLE: List = List::new(
    "\
    接受, 全部接受, 接受全部, 接受所有, 同意, 我同意, 同意并继续, 允许, 允許, 接受並繼續, 同意する, すべて同意, すべて受け入れる, 同意して続行, \
    同意して続ける, 許可, 許可する, 承諾する, 수락, 모두 수락, 동의, 모두 동의, 동의함, 허용, ยอมรับ, ยอมรับทั้งหมด",
);
/// What signs somebody in, wherever it is in a name.
static SIGNS_IN: List = List::new(
    "\
    sign in, signin, log in, login, log on, logon, sign on, anmelden, einloggen, se connecter, connexion, s'identifier, \
    iniciar sesión, iniciar sessão, entrar, fazer login, accedi, inloggen, aanmelden, logga in, log ind, logg inn, zaloguj, \
    zaloguj się, oturum aç, giriş yap, войти, تسجيل الدخول, התחברות, लॉग इन, đăng nhập, masuk, \
    登录, 登錄, 登入, ログイン, サインイン, 로그인, เข้าสู่ระบบ",
);

pub(crate) const TOO_LONG: &str = "It lies in more pages than a question can name, so nobody was asked.";
/// Said where a page keeps something by a button that may do more than that.
pub(crate) const NOT_ALL: &str = ". Nothing says what else it does";

/// What the names of all that a step uses say that it may come to.
pub(crate) fn hint(names: &[String]) -> Option<&'static str> {
    let any = |is: &dyn Fn(&str) -> bool| names.iter().any(|name| is(name));
    if any(&uploads) {
        Some("may attach a file")
    } else if any(&signs_in) {
        Some("may sign you in")
    } else {
        any(&agrees).then_some("may agree to something")
    }
}

/// Whether a name signs somebody in.
pub(crate) fn signs_in(name: &str) -> bool {
    let words = spaced(&readable(name));
    SIGNS_IN.has(&words)
}

fn agrees(name: &str) -> bool {
    let words = spaced(&readable(name));
    let first = |e: &str| words.trim_start().strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    names::agrees(name) || ACCEPTS_WHOLE.is(&words) || ACCEPTS.all().any(first)
}
