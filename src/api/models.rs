//! Tolerant parsing of the gateway's `/models` payload.
//!
//! The gateway is OpenAI-compatible but adds optional metadata (context window,
//! pricing, tags). Every field other than the id is treated as optional so an
//! unknown shape never breaks the model selector.

use serde_json::Value;

use super::error::ApiError;
use crate::model::{title_case, ModelInfo};

/// Model kinds that cannot answer a chat completion.
const NON_TEXT_KINDS: [&str; 7] = [
    "embedding",
    "embeddings",
    "image",
    "audio",
    "speech",
    "rerank",
    "moderation",
];

pub fn parse_models(body: &Value) -> Result<Vec<ModelInfo>, ApiError> {
    let list = body
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| body.get("models").and_then(Value::as_array))
        .or_else(|| body.as_array())
        .ok_or_else(|| {
            ApiError::Protocol(
                "The gateway returned a model list this app does not recognise.".into(),
            )
        })?;

    let mut models: Vec<ModelInfo> = list.iter().filter_map(parse_model).collect();
    models.sort_by(|a, b| a.label().to_lowercase().cmp(&b.label().to_lowercase()));
    models.dedup_by(|a, b| a.id == b.id);

    if models.is_empty() {
        return Err(ApiError::Protocol(
            "The gateway returned no text-generation models for this key.".into(),
        ));
    }
    Ok(models)
}

fn parse_model(value: &Value) -> Option<ModelInfo> {
    if !value.is_object() {
        return None;
    }
    let id = str_at(value, &["id", "slug", "model", "name"])?;
    if id.trim().is_empty() {
        return None;
    }

    let kind = str_at(value, &["type", "kind", "model_type"])
        .unwrap_or_default()
        .to_lowercase();
    if NON_TEXT_KINDS.iter().any(|k| kind == *k) {
        return None;
    }

    let output_modalities = str_list(value, &["output_modalities", "modalities_out"])
        .or_else(|| str_list(value, &["modalities", "outputs"]));
    if let Some(mods) = &output_modalities {
        if !mods.is_empty() && !mods.iter().any(|m| m.eq_ignore_ascii_case("text")) {
            return None;
        }
    }

    let name = str_at(value, &["name", "display_name", "label", "title"])
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| pretty_name(&id));

    let provider = str_at(value, &["provider", "owned_by", "vendor", "provider_name"])
        .or_else(|| id.split_once('/').map(|(p, _)| p.to_string()));

    let context_window = num_at(
        value,
        &[
            "context_window",
            "context_length",
            "limit.context",
            "top_provider.context_length",
            "max_context_tokens",
            "input_token_limit",
        ],
    );

    let max_output_tokens = num_at(
        value,
        &[
            "max_tokens",
            "max_output_tokens",
            "max_completion_tokens",
            "limit.output",
            "top_provider.max_completion_tokens",
            "output_token_limit",
        ],
    );

    let input_cost_per_million = cost_at(
        value,
        &["pricing.prompt", "pricing.input", "pricing.input_per_million"],
        &["input_price_per_million", "input_cost_per_million"],
    );
    let output_cost_per_million = cost_at(
        value,
        &[
            "pricing.completion",
            "pricing.output",
            "pricing.output_per_million",
        ],
        &["output_price_per_million", "output_cost_per_million"],
    );

    let supported = str_list(value, &["supported_parameters", "parameters"]);
    let supports_temperature = supported
        .as_ref()
        .map(|params| params.iter().any(|p| eq_any(p, &["temperature", "temp"])))
        .unwrap_or(true);
    let supports_max_tokens = supported
        .as_ref()
        .map(|params| {
            params.iter().any(|p| {
                eq_any(
                    p,
                    &["max_tokens", "max_completion_tokens", "max_output_tokens"],
                )
            })
        })
        .unwrap_or(true);

    let mut tags = str_list(value, &["tags", "categories", "features"]).unwrap_or_default();
    if tags.is_empty() {
        if let Some(caps) = str_list(value, &["capabilities"]) {
            tags = caps;
        }
    }

    let created = num_at(value, &["created", "created_at", "release_date"]).map(|n| n as i64);

    Some(ModelInfo {
        id: id.clone(),
        name,
        description: str_at(value, &["description", "summary", "about"]),
        provider,
        context_window,
        max_output_tokens,
        input_cost_per_million,
        output_cost_per_million,
        tags,
        created,
        supports_temperature,
        supports_max_tokens,
    })
}

fn eq_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.eq_ignore_ascii_case(n))
}

fn pretty_name(id: &str) -> String {
    let tail = id.split('/').next_back().unwrap_or(id);
    title_case(tail)
}

fn lookup<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for part in path.split('.') {
        current = current.get(part)?;
    }
    if current.is_null() {
        None
    } else {
        Some(current)
    }
}

fn str_at(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|k| lookup(value, k))
        .find_map(|v| v.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty() || keys.contains(&"name"))
}

fn num_at(value: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter().filter_map(|k| lookup(value, k)).find_map(|v| {
        v.as_u64().or_else(|| {
            v.as_str()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .map(|f| f as u64)
        })
    })
}

/// Prices arrive either as a per-token number (`0.000003`) or already scaled.
fn cost_at(value: &Value, per_token_keys: &[&str], per_million_keys: &[&str]) -> Option<f64> {
    for key in per_million_keys {
        if let Some(v) = lookup(value, key) {
            if let Some(n) = as_f64(v) {
                return Some(n);
            }
        }
    }
    for key in per_token_keys {
        if let Some(v) = lookup(value, key) {
            if let Some(n) = as_f64(v) {
                // Anything this small is definitely a per-token price.
                return Some(if n < 1.0 { n * 1_000_000.0 } else { n });
            }
        }
    }
    None
}

fn as_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .filter(|n| n.is_finite() && *n >= 0.0)
}

fn str_list(value: &Value, keys: &[&str]) -> Option<Vec<String>> {
    keys.iter().filter_map(|k| lookup(value, k)).find_map(|v| {
        if let Some(arr) = v.as_array() {
            Some(
                arr.iter()
                    .filter_map(|item| {
                        item.as_str().map(|s| s.to_string()).or_else(|| {
                            item.get("name").and_then(|n| n.as_str()).map(|s| s.to_string())
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        } else if let Some(s) = v.as_str() {
            Some(
                s.split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect(),
            )
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_minimal_openai_shape() {
        let body = json!({
            "object": "list",
            "data": [
                {"id": "gpt-5", "object": "model", "created": 1690000000, "owned_by": "openai"},
                {"id": "anthropic/claude-sonnet-4", "object": "model", "owned_by": "anthropic"}
            ]
        });
        let models = parse_models(&body).unwrap();
        assert_eq!(models.len(), 2);
        let claude = models.iter().find(|m| m.id.contains("claude")).unwrap();
        assert_eq!(claude.provider_label(), "Anthropic");
        assert_eq!(claude.name, "Claude Sonnet 4");
        assert!(claude.supports_temperature);
    }

    #[test]
    fn reads_limits_pricing_and_supported_parameters() {
        let body = json!({
            "data": [{
                "id": "openai/gpt-5",
                "name": "GPT-5",
                "description": "Frontier reasoning model.",
                "context_window": 400000,
                "top_provider": {"max_completion_tokens": 128000},
                "pricing": {"prompt": "0.00000125", "completion": "0.00001"},
                "supported_parameters": ["max_tokens", "tools"],
                "tags": ["reasoning", "text"]
            }]
        });
        let m = &parse_models(&body).unwrap()[0];
        assert_eq!(m.context_label().as_deref(), Some("400k ctx"));
        assert_eq!(m.max_output_tokens, Some(128000));
        assert_eq!(m.input_cost_per_million, Some(1.25));
        assert_eq!(m.output_cost_per_million, Some(10.0));
        assert!(m.supports_max_tokens);
        assert!(!m.supports_temperature, "temperature not advertised");
        assert!(m.matches("reasoning"));
    }

    #[test]
    fn filters_out_non_text_models() {
        let body = json!({
            "data": [
                {"id": "text-embedding-3-large", "type": "embedding"},
                {"id": "flux-pro", "output_modalities": ["image"]},
                {"id": "gpt-5", "output_modalities": ["text"]}
            ]
        });
        let models = parse_models(&body).unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "gpt-5");
    }

    #[test]
    fn accepts_bare_array_and_dedupes() {
        let body = json!([{"id": "a"}, {"id": "a"}, {"id": "b"}]);
        assert_eq!(parse_models(&body).unwrap().len(), 2);
    }

    #[test]
    fn unusable_payload_is_a_protocol_error() {
        assert!(matches!(
            parse_models(&json!({"error": {"message": "nope"}})),
            Err(ApiError::Protocol(_))
        ));
        assert!(parse_models(&json!({"data": []})).is_err());
    }
}
