//! Questions of an engine with fields to fill in, `elicitation/create` in ACP.

use agent_client_protocol::v1::schema::{
    CreateElicitationRequest, ElicitationMode, ElicitationPropertySchema as Field,
    ElicitationSchema, MultiSelectItems, StringPropertySchema,
};
use serde_json::{Map, Value};

/// The fields. Nothing if it isn't a form, such as a page to open, which Flab doesn't announce.
pub fn fields(request: &Value) -> Option<ElicitationSchema> {
    let request: CreateElicitationRequest = serde_json::from_value(request.clone()).ok()?;
    match request.mode {
        ElicitationMode::Form(form) => Some(form.requested_schema),
        _ => None,
    }
}

/// Whether Flab knows all kinds of fields in it. If not, it can only be skipped.
pub fn is_known(form: &ElicitationSchema) -> bool {
    form.properties.values().all(|field| match field {
        Field::Array(list) => choices(&list.items).is_some(),
        Field::Other(_) => false,
        Field::String(_) | Field::Number(_) | Field::Integer(_) | Field::Boolean(_) => true,
        _ => false,
    })
}

/// Says what is wrong with these values. The engine has to check a `pattern` or a `format` itself.
pub fn check(form: &ElicitationSchema, values: &Map<String, Value>) -> Result<(), String> {
    if !is_known(form) {
        return Err(
            "this form can only be skipped, because it has a field that Flab doesn't know".into(),
        );
    }
    let mut required = form.required.iter().flatten();
    if let Some(name) = required.find(|name| !values.contains_key(*name)) {
        return Err(format!("{name} is missing"));
    }
    for (name, value) in values {
        let field = form.properties.get(name);
        let field = field.ok_or_else(|| format!("there is no field {name}"))?;
        if !fits(field, value) {
            return Err(format!("{name} can't be {value}"));
        }
    }
    Ok(())
}

fn fits(field: &Field, value: &Value) -> bool {
    match field {
        Field::String(field) => value.as_str().is_some_and(|text| is_text(field, text)),
        Field::Number(field) => value.as_f64().is_some_and(|number| {
            field.minimum.is_none_or(|least| number >= least)
                && field.maximum.is_none_or(|most| number <= most)
        }),
        Field::Integer(field) => value.as_i64().is_some_and(|number| {
            field.minimum.is_none_or(|least| number >= least)
                && field.maximum.is_none_or(|most| number <= most)
        }),
        Field::Boolean(_) => value.is_boolean(),
        Field::Array(field) => {
            let (Some(list), Some(choices)) = (value.as_array(), choices(&field.items)) else {
                return false;
            };
            let count = list.len() as u64;
            field.min_items.is_none_or(|least| count >= least)
                && field.max_items.is_none_or(|most| count <= most)
                && list
                    .iter()
                    .all(|one| one.as_str().is_some_and(|one| choices.contains(&one)))
        }
        _ => false,
    }
}

fn is_text(field: &StringPropertySchema, text: &str) -> bool {
    let length = text.chars().count();
    let least = field.min_length.unwrap_or(0) as usize;
    let most = field.max_length.map_or(usize::MAX, |most| most as usize);
    let is_choice = |all: &Vec<String>| all.iter().any(|one| one == text);
    let is_option = |all: &Vec<_>| {
        let mut all = all.iter();
        all.any(|one: &agent_client_protocol::v1::schema::EnumOption| one.value == text)
    };
    (least..=most).contains(&length)
        && field.enum_values.as_ref().is_none_or(is_choice)
        && field.one_of.as_ref().is_none_or(is_option)
}

fn choices(items: &MultiSelectItems) -> Option<Vec<&str>> {
    match items {
        MultiSelectItems::String(items) => Some(items.values.iter().map(String::as_str).collect()),
        MultiSelectItems::Titled(items) => {
            let options = items.options.iter();
            Some(options.map(|option| option.value.as_str()).collect())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn form(properties: &Value, required: &Value) -> ElicitationSchema {
        let request = json!({
            "mode": "form", "sessionId": "s", "message": "Which one?",
            "requestedSchema": {"type": "object", "properties": properties, "required": required},
        });
        fields(&request).expect("a form")
    }

    #[test]
    fn only_values_that_fit_are_accepted() {
        let form = form(
            &json!({
                "one": {"type": "string", "oneOf": [{"const": "a", "title": "A"}]},
                "old": {"type": "string", "enum": ["x", "y"]},
                "more": {"type": "array", "maxItems": 1,
                    "items": {"anyOf": [{"const": "a", "title": "A"}, {"const": "b", "title": "B"}]}},
                "text": {"type": "string", "minLength": 1, "maxLength": 3},
                "count": {"type": "integer", "minimum": 1},
                "share": {"type": "number", "maximum": 1},
                "sure": {"type": "boolean"},
            }),
            &json!(["one"]),
        );
        assert!(is_known(&form));
        let check = |values: Value| check(&form, values.as_object().unwrap());
        check(json!({"one": "a"})).unwrap();
        check(json!({
            "one": "a", "old": "y", "more": ["b"], "text": "äöü", "count": 2, "share": 0.5,
            "sure": false,
        }))
        .unwrap();
        for (values, expected) in [
            (json!({}), "one is missing"),
            (json!({"one": "b"}), "one can't be"),
            (json!({"one": "a", "old": "z"}), "old can't be"),
            (json!({"one": "a", "more": ["c"]}), "more can't be"),
            (json!({"one": "a", "more": ["a", "b"]}), "more can't be"),
            (json!({"one": "a", "text": ""}), "text can't be"),
            (json!({"one": "a", "text": "four"}), "text can't be"),
            (json!({"one": "a", "text": null}), "text can't be"),
            (json!({"one": "a", "count": 1.5}), "count can't be"),
            (json!({"one": "a", "count": 0}), "count can't be"),
            (json!({"one": "a", "share": 2}), "share can't be"),
            (json!({"one": "a", "sure": "yes"}), "sure can't be"),
            (json!({"one": "a", "two": "a"}), "no field two"),
        ] {
            let error = check(values.clone()).unwrap_err();
            assert!(error.contains(expected), "{values}: {error}");
        }
    }

    #[test]
    fn a_form_with_an_unknown_field_can_only_be_skipped() {
        for field in [
            json!({"type": "colour"}),
            json!({"type": "array", "items": {"type": "colour"}}),
        ] {
            let form = form(&json!({"x": field}), &json!([]));
            assert!(!is_known(&form));
            assert!(check(&form, &Map::new()).unwrap_err().contains("skipped"));
        }
        let page = json!({
            "mode": "url", "sessionId": "s", "message": "x", "elicitationId": "1",
            "url": "https://example.com",
        });
        assert!(fields(&page).is_none());
    }
}
