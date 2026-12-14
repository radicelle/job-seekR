use std::collections::HashMap;

use async_trait::async_trait;
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::scrape::{IntegrationStatus, ProviderCredentials};
use jobseekr_domain::ports::CredentialsRepository;
use sqlx::{PgPool, Row};

use super::query::repo_err;
use crate::security::vault::{CredentialVault, default_integration_catalog, mask_client_id};

/// Postgres-backed encrypted `CredentialsRepository` using AES-256-GCM.
#[derive(Clone)]
pub struct PgCredentialsRepository {
    pool: PgPool,
    vault: CredentialVault,
}

impl PgCredentialsRepository {
    pub fn new(pool: PgPool, vault: CredentialVault) -> Self {
        Self { pool, vault }
    }
}

#[async_trait]
impl CredentialsRepository for PgCredentialsRepository {
    async fn upsert(
        &self,
        provider: &str,
        creds: &ProviderCredentials,
    ) -> Result<IntegrationStatus, DomainError> {
        let masked = mask_client_id(&creds.client_id);
        let encrypted = self.vault.encrypt_json(creds)?;
        sqlx::query(
            r#"
            INSERT INTO provider_credentials (provider, client_id_masked, encrypted_payload, updated_at)
            VALUES ($1, $2, $3, NOW())
            ON CONFLICT (provider) DO UPDATE SET
                client_id_masked = EXCLUDED.client_id_masked,
                encrypted_payload = EXCLUDED.encrypted_payload,
                updated_at = NOW()
            "#,
        )
        .bind(provider)
        .bind(&masked)
        .bind(&encrypted)
        .execute(&self.pool)
        .await
        .map_err(repo_err)?;

        let mut catalog = default_integration_catalog();
        if let Some(entry) = catalog.iter_mut().find(|i| i.provider == provider) {
            entry.connected = true;
            entry.client_id_masked = Some(masked);
            return Ok(entry.clone());
        }
        Err(DomainError::UnknownPlatform {
            slug: provider.to_string(),
        })
    }

    async fn get_decrypted(
        &self,
        provider: &str,
    ) -> Result<Option<ProviderCredentials>, DomainError> {
        let row = sqlx::query(
            "SELECT encrypted_payload FROM provider_credentials WHERE provider = $1",
        )
        .bind(provider)
        .fetch_optional(&self.pool)
        .await
        .map_err(repo_err)?;

        match row {
            Some(r) => {
                let payload: String = r.try_get("encrypted_payload").map_err(repo_err)?;
                Ok(Some(self.vault.decrypt_json::<ProviderCredentials>(&payload)?))
            }
            None => Ok(None),
        }
    }

    async fn list_statuses(&self) -> Result<Vec<IntegrationStatus>, DomainError> {
        let rows = sqlx::query("SELECT provider, client_id_masked FROM provider_credentials")
            .fetch_all(&self.pool)
            .await
            .map_err(repo_err)?;

        let mut map: HashMap<String, String> = HashMap::new();
        for row in rows {
            let provider: String = row.try_get("provider").map_err(repo_err)?;
            let masked: String = row.try_get("client_id_masked").map_err(repo_err)?;
            map.insert(provider, masked);
        }

        let mut catalog = default_integration_catalog();
        for item in &mut catalog {
            if let Some(masked) = map.get(&item.provider) {
                item.connected = true;
                item.client_id_masked = Some(masked.clone());
            }
        }
        Ok(catalog)
    }

    async fn delete(&self, provider: &str) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM provider_credentials WHERE provider = $1")
            .bind(provider)
            .execute(&self.pool)
            .await
            .map_err(repo_err)?;
        Ok(())
    }
}
