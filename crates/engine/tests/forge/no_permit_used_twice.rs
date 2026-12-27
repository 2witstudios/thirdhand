use engine::guard::Permit;
use engine::hands::Hands;

fn twice(hands: &dyn Hands, permit: Permit) {
    let _ = hands.act(permit, hands.now());
    let _ = hands.act(permit, hands.now());
}

fn main() {}
