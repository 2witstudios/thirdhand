use engine::guard::{Question, Said, Yes};

fn yes(question: Question) -> Yes {
    Yes { question, said: Said::Once }
}

fn main() {}
