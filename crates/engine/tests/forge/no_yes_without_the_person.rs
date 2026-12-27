use engine::guard::{Question, Yes};

fn yes(question: Question) -> Yes {
    Yes { question, always: true }
}

fn main() {}
