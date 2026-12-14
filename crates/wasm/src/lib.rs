use chrono::Utc;
use jobseekr_domain::model::facets::DomainMetadata;
use jobseekr_domain::model::filter::{JobFilter, validate_filter};
use jobseekr_domain::model::job::JobOffer;
use jobseekr_domain::services::dedup::deduplicate_offers;
use jobseekr_domain::services::facets::compute_facets as domain_compute_facets;
use jobseekr_domain::services::filtering::filter_and_rank_jobs as domain_filter_and_rank;
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    value
        .serialize(&serializer)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

fn from_js<T: serde::de::DeserializeOwned>(val: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(val).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Returns all French pure-player platforms, contract types, remote policies, and experience levels
/// directly from the shared Rust DDD model.
#[wasm_bindgen]
pub fn domain_metadata() -> Result<JsValue, JsValue> {
    to_js(&DomainMetadata::current())
}

/// Validates a `JobFilter` using the exact same domain invariants as the Rust backend.
#[wasm_bindgen]
pub fn validate_filter_js(filter: JsValue) -> Result<JsValue, JsValue> {
    let parsed: JobFilter = from_js(filter)?;
    match validate_filter(&parsed) {
        Ok(()) => to_js(&true),
        Err(err) => Err(JsValue::from_str(&err.to_string())),
    }
}

/// Filters, scores, ranks, computes facets, and paginates `jobs` entirely in WebAssembly.
#[wasm_bindgen]
pub fn filter_and_rank_jobs(jobs: JsValue, filter: JsValue) -> Result<JsValue, JsValue> {
    let parsed_jobs: Vec<JobOffer> = from_js(jobs)?;
    let parsed_filter: JobFilter = from_js(filter)?;

    #[cfg(target_arch = "wasm32")]
    let start_ms = js_sys_now();
    #[cfg(not(target_arch = "wasm32"))]
    let start_ms = 0.0_f64;

    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
    let mut response = domain_filter_and_rank(&parsed_jobs, &parsed_filter, Utc::now())
        .map_err(|e| JsValue::from_str(&e.to_string()))?;

    #[cfg(target_arch = "wasm32")]
    {
        let elapsed = (js_sys_now() - start_ms).max(0.0);
        response.elapsed_ms = elapsed.round() as u64;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = start_ms;
    }

    to_js(&response)
}

/// Computes facet counts for a list of `JobOffer`s.
#[wasm_bindgen]
pub fn compute_facets(jobs: JsValue) -> Result<JsValue, JsValue> {
    let parsed_jobs: Vec<JobOffer> = from_js(jobs)?;
    let facets = domain_compute_facets(parsed_jobs.iter());
    to_js(&facets)
}

/// Deduplicates job offers across French platforms using the Rust DDD deduplication service.
#[wasm_bindgen]
pub fn deduplicate_jobs(jobs: JsValue) -> Result<JsValue, JsValue> {
    let parsed_jobs: Vec<JobOffer> = from_js(jobs)?;
    let deduped = deduplicate_offers(parsed_jobs);
    to_js(&deduped)
}

#[cfg(target_arch = "wasm32")]
fn js_sys_now() -> f64 {
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = ["globalThis", "performance"], js_name = now)]
        fn perf_now() -> f64;
    }
    perf_now()
}
