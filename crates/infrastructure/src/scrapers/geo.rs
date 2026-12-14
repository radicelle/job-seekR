use std::collections::HashMap;
use std::sync::Arc;

use jobseekr_domain::services::filtering::fold_accents_lower;
use serde_json::Value;
use tokio::sync::RwLock;

use crate::scrapers::http_client::{FetchResult, HttpScraperClient};

/// Resolved French commune metadata for France Travail (INSEE code) and Free-Work (`locationKeys`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommune {
    pub insee_code: String,
    pub freework_key: String,
}

/// Resolves French city names to official INSEE codes and Free-Work location keys
/// via `https://geo.api.gouv.fr/communes`, with an in-memory cache.
#[derive(Clone)]
pub struct FrenchGeoResolver {
    base_url: String,
    http: HttpScraperClient,
    cache: Arc<RwLock<HashMap<String, Option<ResolvedCommune>>>>,
}

impl FrenchGeoResolver {
    pub fn new(http: HttpScraperClient) -> Self {
        Self::with_base_url("https://geo.api.gouv.fr", http)
    }

    pub fn with_base_url(base_url: impl Into<String>, http: HttpScraperClient) -> Self {
        Self {
            base_url: base_url.into(),
            http,
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn resolve(&self, city: &str) -> Option<ResolvedCommune> {
        let trimmed = city.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("france") {
            return None;
        }

        let cache_key = fold_accents_lower(trimmed);
        if let Some(cached) = self.cache.read().await.get(&cache_key).cloned() {
            return cached;
        }

        let mut resolved = self.query_commune(trimmed).await;
        if resolved.is_none() && trimmed.len() >= 5 && trimmed.ends_with(['s', 'S']) {
            let singular = &trimmed[..trimmed.len() - 1];
            resolved = self.query_commune(singular).await;
        }

        self.cache
            .write()
            .await
            .insert(cache_key, resolved.clone());
        resolved
    }

    async fn query_commune(&self, name: &str) -> Option<ResolvedCommune> {
        let base = self.base_url.trim_end_matches('/');
        let mut parsed = url::Url::parse(&format!("{base}/communes")).ok()?;
        parsed
            .query_pairs_mut()
            .append_pair("nom", name)
            .append_pair("fields", "code,nom,departement,region")
            .append_pair("boost", "population")
            .append_pair("limit", "1");

        let FetchResult::Html(body) = self.http.fetch_json(parsed.as_str()).await else {
            return None;
        };
        let arr = serde_json::from_str::<Value>(&body).ok()?.as_array()?.clone();
        let first = arr.first()?;

        let insee_code = first.get("code")?.as_str()?.trim().to_string();
        if insee_code.is_empty() {
            return None;
        }

        let nom = first.get("nom").and_then(Value::as_str).unwrap_or(name);
        let dept = first
            .get("departement")
            .and_then(|d| d.get("nom"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let region = first
            .get("region")
            .and_then(|r| r.get("nom"))
            .and_then(Value::as_str)
            .unwrap_or("");

        let freework_key = format!(
            "fr~{}~{}~{}",
            slugify(region),
            slugify(dept),
            slugify(nom)
        );

        Some(ResolvedCommune {
            insee_code,
            freework_key,
        })
    }
}

fn slugify(input: &str) -> String {
    let folded = fold_accents_lower(input);
    let mut out = String::with_capacity(folded.len());
    let mut prev_dash = false;
    for ch in folded.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}
