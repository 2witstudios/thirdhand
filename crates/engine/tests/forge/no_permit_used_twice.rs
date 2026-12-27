use engine::guard::Permit;
use engine::hands::Hands;

fn twice(hands: &dyn Hands, permit: Permit) {
    let _ = hands.act(permit);
    let _ = hands.act(permit);
}

fn main() {}
