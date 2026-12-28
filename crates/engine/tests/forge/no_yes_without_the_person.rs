use engine::guard::{Question, Said, Yes};

fn yes(question: Box<Question>) -> Yes {
    Yes { question, said: Said::Once, rests: 0 }
}

fn main() {}
