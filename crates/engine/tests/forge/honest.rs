// What the other files here try to do, done the way it is meant.
use engine::guard::{Case, Guard, Verdict};
use engine::hands::{Action, Answer, App, Hands, Trouble};
use engine::receipt::Receipt;
use engine::table::Table;
use engine::view::View;

fn act(hands: &dyn Hands, table: &Table, app: App, view: &View) -> Option<Result<Answer, Trouble>> {
    let case =
        Case { app, action: Action::Front, view, gone: &[], marked: false, stood: false, now: hands.now() };
    match Guard::default().judge(table, case, None) {
        Verdict::Go(permit) => Some(hands.act(permit, hands.now())),
        _ => None,
    }
}

fn read(receipt: &Receipt) -> bool {
    matches!(receipt, Receipt::Confirmed(_))
}

pub(super) fn main() {
    let _ = (act as fn(_, _, _, _) -> _, read as fn(_) -> _);
}
