//! JSON-RPC as MCP uses it: what a line asks for, by which version of the protocol.

use serde_json::{Map, Value, json};

use crate::About;

/// The protocol without sessions: every request says who asks and what they can do.
pub(crate) const MODERN: &str = "2026-07-28";
/// Those that begin with `initialize`, the newest first.
pub(crate) const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const META: &str = "io.modelcontextprotocol/";
/// What a client can do that keeps a question from its agents, and what marks such a question.
pub(crate) const PERSON_ONLY: &str = "dev.purepoint/person-only";
/// What it can do as well when it shows a whole plan on one card.
const PLAN: &str = "dev.purepoint/person-only-plan";
/// And when it hears of a question's end, by the ID that marks the question.
const RESTING: &str = "dev.purepoint/resting-question";
/// And when it takes a question to the person's phones, and hears of its end as well.
const SIGNED: &str = "dev.purepoint/signed-question";
pub(crate) const ID: &str = "dev.thirdhand/id";

/// What a client says of the agent that calls and of its rules, and what it hears of them.
pub(crate) const CALLER: &str = "dev.purepoint/caller";
pub(crate) const USED: &str = "dev.purepoint/used";
/// Marks the news that a question isn't asked in its chat.
const ELSEWHERE: &str = "dev.purepoint/asked-in-window";

pub(crate) const INVALID_REQUEST: i32 = -32600;
pub(crate) const NO_SUCH_METHOD: i32 = -32601;
pub(crate) const INVALID_PARAMS: i32 = -32602;

/// Something to answer.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub(crate) id: Value,
    pub(crate) method: String,
    pub(crate) params: Value,
    /// Nothing for the older protocols, which said it at the beginning.
    pub(crate) about: Option<Client>,
}

/// What the client says of itself. Only ever shown, never trusted.
#[derive(Clone, Debug, Default)]
pub(crate) struct Client {
    pub(crate) name: String,
    /// It says that it can put a question to the person alone.
    pub(crate) asks: bool,
    /// It says that it can show them a whole plan.
    pub(crate) plans: bool,
    /// It says that it hears when a question is over.
    pub(crate) hears: bool,
    /// It says that it takes a question to the person's phones.
    pub(crate) signs: bool,
}

/// A line that was understood.
pub(crate) enum Message {
    Request(Request),
    /// The client no longer wants the answer to this one.
    Cancelled(Value),
    /// Nothing to answer.
    Other,
}

/// What is wrong with a line, as the answer to it.
#[derive(Debug)]
pub(crate) struct Wrong(pub(crate) Value);

/// Reads one message.
pub(crate) fn read(m: &Value) -> Result<Message, Wrong> {
    let id = m["id"].clone();
    let usable = id.is_string() || id.is_number();
    let named = if usable { id.clone() } else { Value::Null };
    let wrong = |code, why: &str| Err(Wrong(error(&named, code, why, None)));
    if !m.is_object() {
        return wrong(INVALID_REQUEST, "Not a request");
    }
    let params = m["params"].clone();
    let Some(method) = m["method"].as_str().map(str::to_owned) else {
        // An answer to a question we never sent this way.
        let answers = m.get("result").is_some() || m.get("error").is_some();
        return if answers { Ok(Message::Other) } else { wrong(INVALID_REQUEST, "It has no `method`") };
    };
    if m.get("id").is_none() {
        let cancels = method == "notifications/cancelled";
        return Ok(if cancels { Message::Cancelled(params["requestId"].clone()) } else { Message::Other });
    }
    if !usable {
        return wrong(INVALID_REQUEST, "`id` has to be text or a number");
    }
    let meta = |key: &str| params["_meta"].get(format!("{META}{key}"));
    let about = match meta("protocolVersion") {
        None => None,
        Some(Value::String(v)) if v == MODERN => {
            let Some(can) = meta("clientCapabilities").and_then(Value::as_object) else {
                return wrong(INVALID_PARAMS, "`_meta` has to say the client's capabilities");
            };
            let name = name(meta("clientInfo").unwrap_or(&Value::Null));
            let named = |extension| asks(can) && marks(can, extension);
            // Such a question needs no word that the person alone can answer it: their phone signs.
            let signs = forms(can) && marks(can, SIGNED);
            let hears = signs || named(RESTING);
            Some(Client { name, asks: asks(can), plans: named(PLAN), hears, signs })
        }
        Some(v) => {
            let data = json!({"supported": versions(), "requested": v});
            return Err(Wrong(error(&id, -32022, "Unsupported protocol version", Some(data))));
        }
    };
    Ok(Message::Request(Request { id, method, params, about }))
}

/// Whether a client can show a form that only the person answers.
fn asks(can: &Map<String, Value>) -> bool {
    marks(can, PERSON_ONLY) && forms(can)
}

/// Whether it can show a form. Saying nothing about the kinds of question means forms.
fn forms(can: &Map<String, Value>) -> bool {
    let kinds = can.get("elicitation").and_then(Value::as_object);
    kinds.is_some_and(|k| k.is_empty() || k.contains_key("form"))
}

/// Whether a client names this extension.
fn marks(can: &Map<String, Value>, name: &str) -> bool {
    can.get("extensions").is_some_and(|e| e[name].is_object())
}

/// What a client calls itself, short and on one line.
pub(crate) fn name(info: &Value) -> String {
    let name = info["title"].as_str().or(info["name"].as_str()).unwrap_or_default();
    name.chars().filter(|c| !c.is_control()).take(40).collect()
}

pub(crate) fn versions() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(LEGACY).collect()
}

/// What the program can do.
pub(crate) fn capabilities(about: &About) -> Value {
    json!({"tools": {}, "extensions": about.extensions})
}

/// What the program calls itself.
pub(crate) fn server(about: &About) -> Value {
    json!({"name": about.name, "title": about.title, "version": about.version})
}

/// What a message is answered with that changes nothing: a question that is open stays so.
pub(crate) fn refused(id: &Value, why: &str) -> Value {
    error(id, INVALID_PARAMS, why, Some(json!({"dev.thirdhand/refused": true})))
}

pub(crate) fn error(id: &Value, code: i32, why: &str, data: Option<Value>) -> Value {
    let mut error = json!({"code": code, "message": why});
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": error})
}

/// How a request that isn't answered yet goes on: the program asks in its own window for so many seconds.
pub(crate) fn elsewhere(token: &Value, count: u64, name: &str, why: &str, seconds: u64) -> Value {
    let message = format!("{name} asks in its own window on this computer, for {seconds} seconds: {why}");
    let params = json!({"progressToken": token, "progress": count, "message": message,
        "_meta": {ELSEWHERE: {"why": why, "seconds": seconds}}});
    json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": params})
}

/// That a question is over, and how, where no request waits to be told.
pub(crate) fn ended(id: &str, how: &str) -> Value {
    let params = json!({"id": id, "how": how});
    json!({"jsonrpc": "2.0", "method": "notifications/dev.thirdhand/ended", "params": params})
}

/// How far a result is one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// It is the answer.
    Complete,
    /// It is the answer, and stays the same for as long as this program does.
    Lasting,
    /// The client's user has to answer something first.
    InputRequired,
}

/// An answer. The modern protocol wants each one marked and signed.
pub(crate) fn result(about: &About, id: &Value, modern: bool, kind: Kind, mut result: Value) -> Value {
    if modern {
        let word = if kind == Kind::InputRequired { "input_required" } else { "complete" };
        result["resultType"] = json!(word);
        result["_meta"][format!("{META}serverInfo")] = server(about);
        if kind == Kind::Lasting {
            result["ttlMs"] = json!(3_600_000);
            result["cacheScope"] = json!("public");
        }
    }
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan is one of the questions that only the person answers, so it takes both words.
    #[test]
    fn who_can_show_a_plan() {
        let person = "dev.purepoint/person-only";
        let plan = "dev.purepoint/person-only-plan";
        for (named, asks, plans) in [
            (vec![], false, false),
            (vec![person], true, false),
            (vec![plan], false, false),
            (vec![person, plan], true, true),
        ] {
            let extensions: Map<String, Value> = named.iter().map(|n| ((*n).to_owned(), json!({}))).collect();
            let meta = json!({"io.modelcontextprotocol/protocolVersion": MODERN,
                "io.modelcontextprotocol/clientCapabilities": {"elicitation": {}, "extensions": extensions}});
            let said = read(&json!({"id": 1, "method": "ping", "params": {"_meta": meta}}));
            let Ok(Message::Request(Request { about: Some(client), .. })) = said else { unreachable!() };
            assert_eq!((client.asks, client.plans), (asks, plans), "{named:?}");
        }
    }
}
