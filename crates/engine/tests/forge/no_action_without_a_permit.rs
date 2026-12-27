use engine::hands::{Action, Hands};

fn act(hands: &dyn Hands, action: Action) {
    let _ = hands.act(action);
}

fn main() {}
