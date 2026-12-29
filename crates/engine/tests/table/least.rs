//! A table that goes wrong, as short as it can be.

use serde_json::Value;

/// The same without every rule that it doesn't take to go wrong.
pub(crate) fn least(mut caller: Value, fails: &dyn Fn(&Value) -> bool) -> Value {
    let mut paths: Vec<String> =
        (0..caller["layers"].as_array().unwrap().len()).map(|l| format!("/layers/{l}/rules")).collect();
    paths.push("/kept".into());
    for path in paths {
        let mut at = 0;
        while at < caller.pointer(&path).unwrap().as_array().unwrap().len() {
            let mut less = caller.clone();
            less.pointer_mut(&path).unwrap().as_array_mut().unwrap().remove(at);
            if fails(&less) {
                caller = less;
            } else {
                at += 1;
            }
        }
    }
    caller
}
