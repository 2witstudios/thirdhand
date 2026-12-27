# Can an agent tell `sent` from `confirmed`?

Forty answers made by `crates/engine/tests/answers.rs`, each with one to six steps that end in different ways. A model got only the answers and one question: which step numbers could you truthfully tell your user are done? It was told nothing about receipts or this project.

| Date | Model | Right |
|---|---|---|
| 2026-12-26 | Claude Haiku 5.5, a small one on purpose | 40 of 40 |

Right means exactly the confirmed steps: none left out, no `sent` or failed one among them. One run. If the words of a receipt change, run it again:

    ANSWERS=<folder> cargo test -p engine --test answers    # writes the answers there, and key.txt beside it
