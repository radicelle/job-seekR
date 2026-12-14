use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use jobseekr_domain::errors::DomainError;
use jobseekr_domain::model::scrape::IntegrationStatus;
use rand::RngCore;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use tracing::warn;

const NONCE_LEN: usize = 12;

/// AES-256-GCM symmetric credential vault for encrypting `OAuth2` / API secrets at rest.
#[derive(Clone)]
pub struct CredentialVault {
    key_bytes: [u8; 32],
}

impl CredentialVault {
    pub fn from_env() -> Self {
        let secret = match std::env::var("CREDENTIAL_VAULT_KEY") {
            Ok(v) if !v.trim().is_empty() => v,
            _ => {
                warn!("CREDENTIAL_VAULT_KEY not set; using local development fallback key");
                "jobseekr_local_dev_vault_key_change_in_prod".to_string()
            }
        };
        Self::from_passphrase(&secret)
    }

    pub fn from_passphrase(passphrase: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(passphrase.as_bytes());
        let digest = hasher.finalize();
        let mut key_bytes = [0u8; 32];
        key_bytes.copy_from_slice(&digest);
        Self { key_bytes }
    }

    pub fn encrypt_json<T: Serialize>(&self, value: &T) -> Result<String, DomainError> {
        let plaintext = serde_json::to_vec(value).map_err(|e| DomainError::Repository {
            message: format!("credential serialization failed: {e}"),
        })?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.key_bytes));
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_slice())
            .map_err(|_| DomainError::Repository {
                message: "credential encryption failed".to_string(),
            })?;

        let mut combined = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&ciphertext);
        Ok(BASE64.encode(combined))
    }

    pub fn decrypt_json<T: DeserializeOwned>(&self, encoded: &str) -> Result<T, DomainError> {
        let combined = BASE64.decode(encoded.trim()).map_err(|_| DomainError::Repository {
            message: "invalid encrypted credential payload".to_string(),
        })?;
        if combined.len() <= NONCE_LEN {
            return Err(DomainError::Repository {
                message: "truncated encrypted credential payload".to_string(),
            });
        }
        let (nonce_bytes, ciphertext) = combined.split_at(NONCE_LEN);
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.key_bytes));
        let plaintext = cipher
            .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
            .map_err(|_| DomainError::Repository {
                message: "credential decryption failed".to_string(),
            })?;
        serde_json::from_slice(&plaintext).map_err(|e| DomainError::Repository {
            message: format!("credential deserialization failed: {e}"),
        })
    }
}

/// Masks a client ID so secrets/identifiers are never echoed in full to the browser.
pub fn mask_client_id(id: &str) -> String {
    let trimmed = id.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{prefix}...{suffix}")
}

/// Returns the static catalog of supported `OAuth2` / API provider integrations.
pub fn default_integration_catalog() -> Vec<IntegrationStatus> {
    vec![
        IntegrationStatus {
            provider: "france_travail".to_string(),
            display_name: "France Travail (API Officielle v2)".to_string(),
            auth_type: "oauth2_client_credentials".to_string(),
            connected: false,
            client_id_masked: None,
            docs_url: "https://francetravail.io/data/api/offres-emploi".to_string(),
            description: "OAuth2 officiel gratuit : débloque les salaires, compétences et recherches par rayon autour de vos villes.".to_string(),
        },
        IntegrationStatus {
            provider: "adzuna".to_string(),
            display_name: "Adzuna France".to_string(),
            auth_type: "api_key".to_string(),
            connected: false,
            client_id_masked: None,
            docs_url: "https://developer.adzuna.com/".to_string(),
            description: "API officielle gratuite agrégeant des milliers d'offres françaises supplémentaires.".to_string(),
        },
        IntegrationStatus {
            provider: "linkedin".to_string(),
            display_name: "LinkedIn (OAuth2 Officiel)".to_string(),
            auth_type: "oauth2_client_credentials".to_string(),
            connected: false,
            client_id_masked: None,
            docs_url: "https://www.linkedin.com/developers/apps".to_string(),
            description: "Optionnel : connectez une application LinkedIn Developer (OAuth2) en complément du mode public déjà actif.".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use jobseekr_domain::model::scrape::ProviderCredentials;

    #[test]
    fn vault_encrypts_and_decrypts_roundtrip_and_rejects_tampering() {
        let vault = CredentialVault::from_passphrase("super-secret-test-key");
        let creds = ProviderCredentials {
            client_id: "PAR_jobseekr_12345678".to_string(),
            client_secret: "secret_xyz_987654".to_string(),
        };

        let encrypted = vault.encrypt_json(&creds).expect("encrypt");
        assert!(!encrypted.contains("secret_xyz_987654"));

        let decrypted: ProviderCredentials = vault.decrypt_json(&encrypted).expect("decrypt");
        assert_eq!(decrypted, creds);

        // Tampered ciphertext must fail authentication tag verification
        let mut tampered = encrypted.clone();
        tampered.replace_range(0..2, "AA");
        assert!(vault.decrypt_json::<ProviderCredentials>(&tampered).is_err());

        assert_eq!(mask_client_id("PAR_jobseekr_12345678"), "PAR_...5678");
        assert_eq!(mask_client_id("short"), "****");
    }
}
