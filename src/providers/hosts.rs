use super::{collect_model_body, display_model_body};
use crate::config::ProviderConfig;
use anyhow::{Context, Result};
use reqwest::{Client, redirect::Policy};
use serde::Deserialize;
use std::cmp::Ordering;
use std::time::Duration;

pub const USAGE: &str = "usage: /hosts [price|cache|latency|throughput|uptime|ctx|out]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Price,
    Cache,
    Latency,
    Throughput,
    Uptime,
    Ctx,
    Out,
}

impl SortKey {
    pub fn parse(value: Option<&str>) -> Result<Self> {
        let key = match value.unwrap_or("price") {
            "price" => Self::Price,
            "cache" => Self::Cache,
            "latency" => Self::Latency,
            "throughput" => Self::Throughput,
            "uptime" => Self::Uptime,
            "ctx" => Self::Ctx,
            "out" => Self::Out,
            other => anyhow::bail!("{USAGE}, got: {other}"),
        };
        Ok(key)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Price => "price",
            Self::Cache => "cache",
            Self::Latency => "latency",
            Self::Throughput => "throughput",
            Self::Uptime => "uptime",
            Self::Ctx => "ctx",
            Self::Out => "out",
        }
    }

    fn ascending(self) -> bool {
        matches!(self, Self::Price | Self::Cache | Self::Latency)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Percentiles {
    pub p50: f64,
    pub p75: f64,
    pub p90: f64,
    pub p99: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostInfo {
    pub provider_name: String,
    pub slug: String,
    pub context_length: Option<u64>,
    pub prompt_per_million: Option<f64>,
    pub completion_per_million: Option<f64>,
    pub cache_read_per_million: Option<f64>,
    pub discount: Option<f64>,
    pub quantization: Option<String>,
    pub max_completion_tokens: Option<u64>,
    pub supports_tools: bool,
    pub status: i64,
    pub uptime_5m: Option<f64>,
    pub uptime_30m: Option<f64>,
    pub uptime_1d: Option<f64>,
    pub latency: Option<Percentiles>,
    pub throughput: Option<Percentiles>,
}

impl HostInfo {
    pub fn effective_prompt_per_million(&self) -> Option<f64> {
        effective_price(self.prompt_per_million, self.discount)
    }

    pub fn effective_completion_per_million(&self) -> Option<f64> {
        effective_price(self.completion_per_million, self.discount)
    }

    pub fn effective_cache_read_per_million(&self) -> Option<f64> {
        effective_price(self.cache_read_per_million, self.discount)
    }

    /// Display name: provider name plus the endpoint variant suffix when the
    /// slug names one (e.g. `PrimeIntellect` + `flex`).
    pub fn display_name(&self) -> String {
        match self.slug.split_once('/') {
            Some((_, suffix)) if !suffix.is_empty() => {
                format!("{}/{}", self.provider_name, suffix)
            }
            _ => self.provider_name.clone(),
        }
    }
}

fn effective_price(price: Option<f64>, discount: Option<f64>) -> Option<f64> {
    let price = price?;
    let factor = 1.0 - discount.unwrap_or(0.0).clamp(0.0, 1.0);
    Some(price * factor)
}

pub async fn list_hosts(config: &ProviderConfig, model: &str) -> Result<Option<Vec<HostInfo>>> {
    let ProviderConfig::OpenAiCompat {
        api_key, base_url, ..
    } = config
    else {
        return Ok(None);
    };
    if !is_openrouter_base_url(base_url) {
        return Ok(None);
    }
    let url = endpoints_url(base_url, model)?;
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(Policy::none())
        .build()?;
    let mut request = client.get(&url);
    if let Some(api_key) = api_key {
        request = request.bearer_auth(api_key.resolve()?);
    }
    let response = request
        .send()
        .await
        .with_context(|| format!("failed to GET {url}"))?;
    let status = response.status();
    let body = collect_model_body(response, "hosting provider response").await?;
    if !status.is_success() {
        anyhow::bail!(
            "hosting provider listing for {model} failed: {status}: {}",
            display_model_body(&body)
        );
    }
    parse_endpoints(&body).map(Some)
}

fn is_openrouter_base_url(base_url: &str) -> bool {
    reqwest::Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|host| host == "openrouter.ai" || host.ends_with(".openrouter.ai"))
}

fn endpoints_url(base_url: &str, model: &str) -> Result<String> {
    let valid = model.split('/').count() == 2
        && model.split('/').all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        });
    if !valid {
        anyhow::bail!(
            "model id `{model}` is not an author/slug model reference for hosting provider listing"
        );
    }
    Ok(format!(
        "{}/models/{model}/endpoints",
        base_url.trim_end_matches('/')
    ))
}

pub(crate) fn parse_endpoints(body: &[u8]) -> Result<Vec<HostInfo>> {
    let response: EndpointsResponse =
        serde_json::from_slice(body).context("failed to decode hosting provider response")?;
    let mut hosts: Vec<HostInfo> = response
        .data
        .endpoints
        .into_iter()
        .map(endpoint_to_host)
        .collect();
    hosts.sort_by(|a, b| a.slug.cmp(&b.slug));
    Ok(hosts)
}

#[derive(Deserialize)]
struct EndpointsResponse {
    data: EndpointsData,
}

#[derive(Deserialize)]
struct EndpointsData {
    #[serde(default)]
    endpoints: Vec<Endpoint>,
}

#[derive(Deserialize)]
struct Endpoint {
    provider_name: String,
    #[serde(default)]
    tag: Option<String>,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    pricing: serde_json::Value,
    #[serde(default)]
    quantization: Option<String>,
    #[serde(default)]
    max_completion_tokens: Option<u64>,
    #[serde(default)]
    supported_parameters: Vec<String>,
    #[serde(default)]
    status: i64,
    #[serde(default)]
    uptime_last_5m: Option<f64>,
    #[serde(default)]
    uptime_last_30m: Option<f64>,
    #[serde(default)]
    uptime_last_1d: Option<f64>,
    #[serde(default)]
    latency_last_30m: Option<Percentiles>,
    #[serde(default)]
    throughput_last_30m: Option<Percentiles>,
}

fn endpoint_to_host(endpoint: Endpoint) -> HostInfo {
    let slug = endpoint
        .tag
        .filter(|tag| !tag.trim().is_empty())
        .unwrap_or_else(|| slug_from_name(&endpoint.provider_name));
    HostInfo {
        provider_name: endpoint.provider_name,
        slug,
        context_length: endpoint.context_length,
        prompt_per_million: price_value(&endpoint.pricing, "prompt"),
        completion_per_million: price_value(&endpoint.pricing, "completion"),
        cache_read_per_million: price_value(&endpoint.pricing, "input_cache_read"),
        discount: discount_value(&endpoint.pricing),
        quantization: endpoint
            .quantization
            .filter(|value| !value.trim().is_empty()),
        max_completion_tokens: endpoint.max_completion_tokens,
        supports_tools: endpoint.supported_parameters.iter().any(|p| p == "tools"),
        status: endpoint.status,
        uptime_5m: endpoint.uptime_last_5m,
        uptime_30m: endpoint.uptime_last_30m,
        uptime_1d: endpoint.uptime_last_1d,
        latency: endpoint.latency_last_30m,
        throughput: endpoint.throughput_last_30m,
    }
}

fn price_value(pricing: &serde_json::Value, field: &str) -> Option<f64> {
    let value = pricing.get(field)?;
    let per_token = match value {
        serde_json::Value::String(text) => text.trim().parse::<f64>().ok()?,
        serde_json::Value::Number(number) => number.as_f64()?,
        _ => return None,
    };
    (per_token >= 0.0).then_some(per_token * 1_000_000.0)
}

fn discount_value(pricing: &serde_json::Value) -> Option<f64> {
    let value = pricing.get("discount")?;
    let discount = match value {
        serde_json::Value::Number(number) => number.as_f64()?,
        serde_json::Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (0.0..=1.0).contains(&discount).then_some(discount)
}

fn slug_from_name(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_string()
}

/// Sort hosts by `key`; nulls always sort last. When the chosen key has no
/// values at all, falls back to price order and returns true.
pub fn sort_hosts(hosts: &mut [HostInfo], key: SortKey) -> bool {
    let has_value = hosts.iter().any(|host| sort_value(host, key).is_some());
    let effective_key = if has_value { key } else { SortKey::Price };
    let fell_back = !has_value && key != SortKey::Price;
    hosts.sort_by(|a, b| compare_hosts(a, b, effective_key));
    fell_back
}

fn sort_value(host: &HostInfo, key: SortKey) -> Option<f64> {
    let value = match key {
        SortKey::Price => host.effective_prompt_per_million(),
        SortKey::Cache => host.effective_cache_read_per_million(),
        SortKey::Latency => host.latency.map(|stats| stats.p50),
        SortKey::Throughput => host.throughput.map(|stats| stats.p50),
        SortKey::Uptime => host.uptime_30m,
        SortKey::Ctx => host.context_length.map(|value| value as f64),
        SortKey::Out => host.max_completion_tokens.map(|value| value as f64),
    };
    value.filter(|value| !value.is_nan())
}

fn compare_hosts(a: &HostInfo, b: &HostInfo, key: SortKey) -> Ordering {
    let order = match (sort_value(a, key), sort_value(b, key)) {
        (Some(x), Some(y)) => {
            let ordering = x.total_cmp(&y);
            if key.ascending() {
                ordering
            } else {
                ordering.reverse()
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    order
        .then_with(|| {
            if key == SortKey::Price {
                match (
                    a.effective_completion_per_million().filter(|v| !v.is_nan()),
                    b.effective_completion_per_million().filter(|v| !v.is_nan()),
                ) {
                    (Some(x), Some(y)) => {
                        let ordering = x.total_cmp(&y);
                        if key.ascending() {
                            ordering
                        } else {
                            ordering.reverse()
                        }
                    }
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                }
            } else {
                Ordering::Equal
            }
        })
        .then_with(|| a.slug.cmp(&b.slug))
}

pub fn list_header(hosts: &[HostInfo]) -> String {
    let mut header = "host - $prompt/$completion/$cache per 1M, uptime 30m, quant".to_string();
    if hosts.iter().any(|host| !host.supports_tools) {
        header.push_str(", no-tools");
    }
    header
}

pub fn picker_description(host: &HostInfo, key: SortKey) -> String {
    let mut parts = vec![
        format!(
            "{}/{}/{}",
            format_price_cell(host.effective_prompt_per_million()),
            format_price_cell(host.effective_completion_per_million()),
            format_price_cell(host.effective_cache_read_per_million()),
        ),
        format_uptime(host.uptime_30m),
    ];
    if let Some(quant) = known_quant(host.quantization.as_deref()) {
        parts.push(quant.to_string());
    }
    match key {
        SortKey::Price | SortKey::Uptime | SortKey::Cache => {}
        SortKey::Latency => parts.push(match host.latency {
            Some(stats) => format!("latency p50 {:.0}ms", stats.p50),
            None => "latency -".to_string(),
        }),
        SortKey::Throughput => parts.push(match host.throughput {
            Some(stats) => format!("throughput p50 {:.0}t/s", stats.p50),
            None => "throughput -".to_string(),
        }),
        SortKey::Ctx => parts.push(format!("ctx {}", format_count(host.context_length))),
        SortKey::Out => parts.push(format!("out {}", format_count(host.max_completion_tokens))),
    }
    if !host.supports_tools {
        parts.push("no-tools".to_string());
    }
    parts.join("  ")
}

pub fn format_compact_list(hosts: &[HostInfo], key: SortKey) -> String {
    let mut lines = vec![list_header(hosts)];
    lines.extend(
        hosts
            .iter()
            .map(|host| format!("{}  {}", host.display_name(), picker_description(host, key))),
    );
    lines.join("\n")
}

pub fn format_host_detail(host: &HostInfo, model: &str) -> String {
    let mut lines = vec![
        detail_line("provider", &host.provider_name),
        detail_line("slug", &host.slug),
        detail_line("model", model),
        detail_line("context", &format_count(host.context_length)),
        detail_line(
            "prompt",
            &format_per_million(host.effective_prompt_per_million()),
        ),
        detail_line(
            "completion",
            &format_per_million(host.effective_completion_per_million()),
        ),
        detail_line(
            "cache_read",
            &format_per_million(host.effective_cache_read_per_million()),
        ),
    ];
    if let Some(discount) = host.discount.filter(|discount| *discount != 0.0) {
        lines.push(detail_line(
            "list prompt",
            &format_per_million(host.prompt_per_million),
        ));
        lines.push(detail_line(
            "list completion",
            &format_per_million(host.completion_per_million),
        ));
        lines.push(detail_line(
            "discount",
            &format!("{:.0}%", discount * 100.0),
        ));
    }
    lines.push(detail_line(
        "quant",
        &format_quant(host.quantization.as_deref()),
    ));
    lines.push(detail_line(
        "max output",
        &format_count(host.max_completion_tokens),
    ));
    lines.push(detail_line(
        "tools",
        if host.supports_tools { "yes" } else { "no" },
    ));
    lines.push(detail_line("status", &host.status.to_string()));
    lines.push(detail_line("uptime 5m", &format_uptime(host.uptime_5m)));
    lines.push(detail_line("uptime 30m", &format_uptime(host.uptime_30m)));
    lines.push(detail_line("uptime 1d", &format_uptime(host.uptime_1d)));
    lines.push(detail_line(
        "latency 30m",
        &format_percentiles(host.latency, "ms"),
    ));
    lines.push(detail_line(
        "throughput 30m",
        &format_percentiles(host.throughput, "t/s"),
    ));
    lines.join("\n")
}

pub fn format_single_host_detail(provider: &str, model: &str, context: Option<u64>) -> String {
    [
        detail_line("provider", provider),
        detail_line("model", model),
        detail_line("context", &format_count(context)),
        detail_line("prompt", "-"),
        detail_line("completion", "-"),
        detail_line("cache_read", "-"),
        detail_line("tools", "-"),
        detail_line("uptime", "-"),
    ]
    .join("\n")
}

fn detail_line(label: &str, value: &str) -> String {
    format!("{:<16} {}", format!("{label}:"), value)
        .trim_end()
        .to_string()
}

fn format_percentiles(value: Option<Percentiles>, unit: &str) -> String {
    match value {
        Some(stats) => format!(
            "p50 {:.0}{unit} p75 {:.0}{unit} p90 {:.0}{unit} p99 {:.0}{unit}",
            stats.p50, stats.p75, stats.p90, stats.p99
        ),
        None => "-".to_string(),
    }
}

fn format_price(value: f64) -> String {
    let rounded = format!("{value:.4}");
    rounded
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn format_price_cell(value: Option<f64>) -> String {
    match value {
        Some(value) => format!("${}", format_price(value)),
        None => "-".to_string(),
    }
}

fn format_per_million(value: Option<f64>) -> String {
    match value {
        Some(value) => format!("${}/M", format_price(value)),
        None => "-".to_string(),
    }
}

fn format_uptime(value: Option<f64>) -> String {
    match value {
        Some(value) if (value - value.round()).abs() < 0.05 => format!("{value:.0}%"),
        Some(value) => format!("{value:.1}%"),
        None => "-".to_string(),
    }
}

fn known_quant(value: Option<&str>) -> Option<&str> {
    let value = value?.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("unknown") {
        return None;
    }
    Some(value)
}

fn format_quant(value: Option<&str>) -> String {
    known_quant(value).unwrap_or("-").to_string()
}

fn format_count(value: Option<u64>) -> String {
    match value {
        Some(value) => format_thousands(value),
        None => "-".to_string(),
    }
}

fn format_thousands(value: u64) -> String {
    let text = value.to_string();
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index > 0 && (text.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(slug: &str, prompt: Option<f64>, completion: Option<f64>) -> HostInfo {
        HostInfo {
            provider_name: slug.split('/').next().unwrap_or(slug).to_string(),
            slug: slug.to_string(),
            context_length: None,
            prompt_per_million: prompt,
            completion_per_million: completion,
            cache_read_per_million: None,
            discount: None,
            quantization: None,
            max_completion_tokens: None,
            supports_tools: true,
            status: 0,
            uptime_5m: None,
            uptime_30m: None,
            uptime_1d: None,
            latency: None,
            throughput: None,
        }
    }

    const FIXTURE: &str = r#"{
        "data": {
            "endpoints": [
                {
                    "provider_name": "Venice",
                    "tag": "venice/fp8",
                    "context_length": 500000,
                    "pricing": {
                        "prompt": "0.00000002",
                        "completion": "0.00000015",
                        "discount": 0.5
                    },
                    "quantization": "fp8",
                    "max_completion_tokens": 65536,
                    "supported_parameters": ["tools", "temperature"],
                    "status": 0,
                    "uptime_last_5m": 100,
                    "uptime_last_30m": 100,
                    "uptime_last_1d": 99.5,
                    "latency_last_30m": null,
                    "throughput_last_30m": null
                },
                {
                    "provider_name": "Pearl Research",
                    "tag": "pearl-research/fp8",
                    "context_length": 1048576,
                    "pricing": {
                        "prompt": "0.00000004",
                        "completion": "0.0000003",
                        "input_cache_read": "0.000000003"
                    },
                    "quantization": "fp8",
                    "max_completion_tokens": 32768,
                    "supported_parameters": ["temperature"],
                    "status": 0,
                    "uptime_last_30m": 78.57142857142857
                },
                {
                    "provider_name": "Darkbloom",
                    "tag": "darkbloom/int4",
                    "context_length": 1048576,
                    "pricing": {
                        "prompt": "0.000000024",
                        "completion": "0.000000144",
                        "input_cache_read": "0.0000000012",
                        "discount": 0
                    },
                    "quantization": "int4",
                    "max_completion_tokens": 32768,
                    "supported_parameters": ["tools", "tool_choice"],
                    "status": 0,
                    "uptime_last_30m": 100,
                    "latency_last_30m": {"p50": 250, "p75": 300, "p90": 400, "p99": 700},
                    "throughput_last_30m": {"p50": 120, "p75": 100, "p90": 90, "p99": 60}
                }
            ]
        }
    }"#;

    #[test]
    fn parses_endpoints_with_prices_discounts_tools_and_slugs() {
        let hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        assert_eq!(hosts.len(), 3);
        let venice = hosts.iter().find(|h| h.slug == "venice/fp8").unwrap();
        assert_eq!(venice.context_length, Some(500_000));
        assert_eq!(venice.prompt_per_million, Some(0.02));
        assert_eq!(venice.completion_per_million, Some(0.15));
        assert_eq!(venice.discount, Some(0.5));
        assert_eq!(venice.effective_prompt_per_million(), Some(0.01));
        assert_eq!(venice.effective_completion_per_million(), Some(0.075));
        assert!(venice.supports_tools);
        assert_eq!(venice.display_name(), "Venice/fp8");

        let pearl = hosts
            .iter()
            .find(|h| h.slug == "pearl-research/fp8")
            .unwrap();
        assert!(!pearl.supports_tools);
        assert_eq!(pearl.cache_read_per_million, Some(0.003));
        assert_eq!(pearl.effective_cache_read_per_million(), Some(0.003));
        assert_eq!(pearl.display_name(), "Pearl Research/fp8");

        let darkbloom = hosts.iter().find(|h| h.slug == "darkbloom/int4").unwrap();
        assert_eq!(darkbloom.latency.unwrap().p50, 250.0);
        assert_eq!(darkbloom.throughput.unwrap().p50, 120.0);
        assert_eq!(darkbloom.effective_cache_read_per_million(), Some(0.0012));
    }

    #[test]
    fn sorts_by_price_using_effective_discount_prices() {
        let mut hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        assert!(!sort_hosts(&mut hosts, SortKey::Price));
        let order: Vec<&str> = hosts.iter().map(|h| h.slug.as_str()).collect();
        // Venice effective prompt 0.01 (discounted), Darkbloom 0.024, Pearl 0.04.
        assert_eq!(
            order,
            ["venice/fp8", "darkbloom/int4", "pearl-research/fp8"]
        );
    }

    #[test]
    fn sorts_nulls_last_and_reports_all_null_fallback() {
        let mut hosts = vec![
            host("b/one", Some(0.03), Some(0.2)),
            host("a/two", None, None),
            host("c/three", Some(0.01), Some(0.1)),
        ];
        sort_hosts(&mut hosts, SortKey::Price);
        let order: Vec<&str> = hosts.iter().map(|h| h.slug.as_str()).collect();
        assert_eq!(order, ["c/three", "b/one", "a/two"]);

        let mut hosts = vec![
            host("b/one", Some(0.03), Some(0.2)),
            host("a/two", Some(0.01), Some(0.1)),
        ];
        assert!(sort_hosts(&mut hosts, SortKey::Latency));
        let order: Vec<&str> = hosts.iter().map(|h| h.slug.as_str()).collect();
        assert_eq!(order, ["a/two", "b/one"]);
    }

    #[test]
    fn sorts_ctx_and_out_descending_uptime_descending() {
        let mut hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        sort_hosts(&mut hosts, SortKey::Ctx);
        let order: Vec<&str> = hosts.iter().map(|h| h.slug.as_str()).collect();
        assert_eq!(
            order,
            ["darkbloom/int4", "pearl-research/fp8", "venice/fp8"]
        );

        let mut hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        sort_hosts(&mut hosts, SortKey::Uptime);
        let order: Vec<&str> = hosts.iter().map(|h| h.slug.as_str()).collect();
        // venice and darkbloom tie at 100, keep slug order; pearl 78.6 last.
        assert_eq!(
            order,
            ["darkbloom/int4", "venice/fp8", "pearl-research/fp8"]
        );
    }

    #[test]
    fn picker_description_appends_sorted_field_and_no_tools_marker() {
        let hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        let pearl = hosts
            .iter()
            .find(|h| h.slug == "pearl-research/fp8")
            .unwrap();
        let price_row = picker_description(pearl, SortKey::Price);
        assert_eq!(price_row, "$0.04/$0.3/$0.003  78.6%  fp8  no-tools");
        let cache_row = picker_description(pearl, SortKey::Cache);
        assert_eq!(cache_row, price_row);
        let ctx_row = picker_description(pearl, SortKey::Ctx);
        assert!(ctx_row.contains("ctx 1,048,576"), "{ctx_row}");
        let out_row = picker_description(pearl, SortKey::Out);
        assert!(out_row.contains("out 32,768"), "{out_row}");
        let latency_row = picker_description(pearl, SortKey::Latency);
        assert!(latency_row.contains("latency -"), "{latency_row}");

        let darkbloom = hosts.iter().find(|h| h.slug == "darkbloom/int4").unwrap();
        let latency_row = picker_description(darkbloom, SortKey::Latency);
        assert!(latency_row.contains("latency p50 250ms"), "{latency_row}");
        let throughput_row = picker_description(darkbloom, SortKey::Throughput);
        assert!(
            throughput_row.contains("throughput p50 120t/s"),
            "{throughput_row}"
        );

        let mut no_quant = host("plain/one", Some(0.02), Some(0.08));
        no_quant.uptime_30m = Some(100.0);
        assert_eq!(
            picker_description(&no_quant, SortKey::Price),
            "$0.02/$0.08/-  100%"
        );
        no_quant.quantization = Some("  ".to_string());
        assert_eq!(
            picker_description(&no_quant, SortKey::Price),
            "$0.02/$0.08/-  100%"
        );
        no_quant.quantization = Some("unknown".to_string());
        assert_eq!(
            picker_description(&no_quant, SortKey::Price),
            "$0.02/$0.08/-  100%"
        );
    }

    #[test]
    fn list_header_explains_columns_and_only_mentions_no_tools_when_present() {
        let with_tools = vec![host("a/one", Some(0.02), Some(0.08))];
        assert_eq!(
            list_header(&with_tools),
            "host - $prompt/$completion/$cache per 1M, uptime 30m, quant"
        );
        let mut without_tools = host("b/two", Some(0.03), Some(0.09));
        without_tools.supports_tools = false;
        assert_eq!(
            list_header(&[without_tools]),
            "host - $prompt/$completion/$cache per 1M, uptime 30m, quant, no-tools"
        );
    }

    #[test]
    fn detail_block_reports_effective_and_list_prices_with_discount() {
        let hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        let venice = hosts.iter().find(|h| h.slug == "venice/fp8").unwrap();
        let detail = format_host_detail(venice, "qwen/qwen4-35b-a3b");
        assert!(detail.contains("slug:            venice/fp8"), "{detail}");
        assert!(detail.contains("prompt:          $0.01/M"), "{detail}");
        assert!(detail.contains("list prompt:     $0.02/M"), "{detail}");
        assert!(detail.contains("discount:        50%"), "{detail}");
        assert!(detail.contains("tools:           yes"), "{detail}");

        let pearl = hosts
            .iter()
            .find(|h| h.slug == "pearl-research/fp8")
            .unwrap();
        let detail = format_host_detail(pearl, "qwen/qwen4-35b-a3b");
        assert!(detail.contains("tools:           no"), "{detail}");
        assert!(!detail.contains("discount:"), "{detail}");
    }

    #[test]
    fn sort_key_parses_known_values_and_rejects_others() {
        for (value, expected) in [
            (None, SortKey::Price),
            (Some("price"), SortKey::Price),
            (Some("cache"), SortKey::Cache),
            (Some("latency"), SortKey::Latency),
            (Some("throughput"), SortKey::Throughput),
            (Some("uptime"), SortKey::Uptime),
            (Some("ctx"), SortKey::Ctx),
            (Some("out"), SortKey::Out),
        ] {
            assert_eq!(SortKey::parse(value).unwrap(), expected);
        }
        let error = SortKey::parse(Some("quant")).unwrap_err().to_string();
        assert_eq!(
            error,
            "usage: /hosts [price|cache|latency|throughput|uptime|ctx|out], got: quant"
        );
    }

    #[test]
    fn compact_list_and_single_host_detail_are_narrow() {
        let hosts = parse_endpoints(FIXTURE.as_bytes()).unwrap();
        let list = format_compact_list(&hosts, SortKey::Price);
        assert_eq!(list.lines().count(), 4);
        assert!(list.lines().all(|line| line.len() < 100));

        let single = format_single_host_detail("minto", "qwen4-35b-a3b", Some(256_000));
        assert!(single.contains("provider:        minto"), "{single}");
        assert!(single.contains("context:         256,000"), "{single}");
        assert!(single.contains("prompt:          -"), "{single}");
    }

    #[test]
    fn endpoint_url_and_provider_gate() {
        assert_eq!(
            endpoints_url("https://openrouter.ai/api/v1", "qwen/qwen4-35b-a3b").unwrap(),
            "https://openrouter.ai/api/v1/models/qwen/qwen4-35b-a3b/endpoints"
        );
        assert!(endpoints_url("https://openrouter.ai/api/v1", "no-slash").is_err());
        assert!(is_openrouter_base_url("https://openrouter.ai/api/v1"));
        assert!(!is_openrouter_base_url("http://localhost:8098/v1"));
    }
}
