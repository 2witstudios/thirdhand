use engine::guard::Permit;

// What a permit holds can't be written down outside the guard.
fn permit(leave: Box<engine::guard::Leave>) -> Permit {
    Permit(leave)
}

fn main() {}
