use engine::guard::{Basis, Question, Yes};

fn yes(question: Question) -> Yes {
    Yes { question, basis: Basis::Person }
}

fn main() {}
