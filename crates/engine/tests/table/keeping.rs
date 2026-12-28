//! In few of the tables drawn for every kind do two rules meet that are about keeping and about what that was before. In
//! these nothing else is.
use crate::{BUTTONS, Step, each, layer, roll, rule, same};
use serde_json::json;

#[test]
fn the_same_where_all_is_about_keeping() {
    let keeps = BUTTONS.iter().position(|(_, does)| does[0] == "keep").unwrap();
    each(30, 20_000, &|dice, _, step| {
        let step = Step { button: keeps + roll(dice, 2), sum: false, ..step };
        let rules = (0..=roll(dice, 3)).map(|n| {
            let answer = ["allow", "ask", "never"][roll(dice, 3)];
            let mut one = rule(dice, step, n.to_string(), answer);
            one["what"] = json!(["keep", "unclear"][roll(dice, 2)]);
            let place = !(one["site"].is_null() && one["app"].is_null());
            if place && answer != "allow" && roll(dice, 3) == 0 {
                one["control"] = json!(BUTTONS[step.button].0);
            }
            one
        });
        let rules = rules.collect();
        let level = ["ask", "full", "full", "full"][roll(dice, 4)];
        same(json!({"layers": [layer(level, rules)], "kept": []}), step);
    });
}
