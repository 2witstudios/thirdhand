//! Apple's closed lists, held against Apple's own file where that is at hand.

use app_store::check::AGE;
use app_store::lists::{AGE_EXTRA, OFTEN};
use asc::api::apple_file::file;
use serde_json::Value;

#[test]
fn the_answers_about_age_are_apples() {
    let Some(api) = file() else { return };
    let schemas = &api["components"]["schemas"];
    let of = &schemas["AgeRatingDeclarationUpdateRequest"]["properties"]["data"]["properties"]["attributes"]
        ["properties"];
    let answers = |question: &str| -> Vec<&str> {
        let one = &of[question];
        assert!(one.is_object(), "Apple has no question {question}");
        let to = one["$ref"].as_str().or(one["allOf"][0]["$ref"].as_str());
        let one = to.map_or(one, |to| &schemas[to.rsplit('/').next().unwrap()]);
        one["enum"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
    };
    for (question, all) in AGE_EXTRA {
        assert_eq!(answers(question), all, "{question}");
    }
    for (question, _) in AGE.iter().filter(|q| q.1) {
        assert!(OFTEN.iter().all(|o| answers(question).contains(o)), "{question}");
    }
}
