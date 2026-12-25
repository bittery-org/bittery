//! Which answers a request can have. `scripts/answers.json` says it for the generator, so that a native app
//! which names a request also understands every answer to it. Each test that asks the Runtime something
//! compares what comes with that table.
use super::RuntimeResponse;
use std::{collections::BTreeMap, sync::LazyLock};

static ANSWERS: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| {
    let table = include_str!("../../../../scripts/answers.json");
    serde_json::from_str(table).expect("the table of answers")
});

pub(crate) fn type_of(shape: &impl serde::Serialize) -> String {
    let value = serde_json::to_value(shape).expect("a shape of the protocol");
    value["type"].as_str().expect("a type").to_owned()
}

pub(crate) fn check(request: &str, response: &RuntimeResponse) {
    let answer = type_of(response);
    let known = ANSWERS.get(request).is_some_and(|it| it.contains(&answer));
    assert!(
        known,
        "scripts/answers.json does not know that {request} answers {answer}"
    );
}
