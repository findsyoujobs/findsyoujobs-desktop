use serde_json::{Value, json};

/// The price to send with a press: the one that `shown` names, or one that nobody knows when it names none.
pub fn price(shown: &Value) -> Value {
    match &shown["price"] {
        Value::Null => json!({ "provider": "openrouter", "model": "a-model", "each_usd": null }),
        price => price.clone(),
    }
}
