//! OIDC bearer-token validation (RS256) with cached JWKS.
//!
//! Discovery (when `issuer_url` is configured and no explicit `jwks_uri` is
//! set) uses `openidconnect`'s `CoreProviderMetadata::discover_async`.
//! JWKS retrieval/caching and raw JWT verification use `reqwest` +
//! `jsonwebtoken` so each failure mode maps to a distinct [`SsoError`]
//! variant: discovery/JWKS transport problems → [`SsoError::DiscoveryFailure`],
//! signature mismatch → [`SsoError::SignatureInvalid`], past `exp` →
//! [`SsoError::Expired`], everything else claim/shape-related →
//! [`SsoError::InvalidToken`].
//!
//! JWKS are cached in a `std::sync::Mutex` with a ~10 minute TTL and refreshed
//! once on an unknown `kid`. The mutex is never held across `.await`.

use super::mapping::{JsonClaims, build_identity};
use super::{SsoError, SsoIdentity};
use gateway_config::schema::SsoAttributeMapping;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const JWKS_TTL: Duration = Duration::from_secs(600);
/// Leeway (seconds) applied to the manual `exp` check.
const TOKEN_LEEWAY_SECS: i64 = 60;

/// RSA JWK public key components (base64url, unpadded).
#[derive(Debug, Clone)]
pub(crate) struct RsaJwk {
    pub n: String,
    pub e: String,
}

#[derive(Debug)]
pub(crate) struct JwksCache {
    fetched_at: Instant,
    keys: HashMap<String, RsaJwk>,
}

#[derive(Debug)]
pub(crate) struct OidcValidator {
    issuer: Option<String>,
    client_id: Option<String>,
    jwks_uri: Option<String>,
    http: reqwest::Client,
    /// Crate-internal so tests (and future warm-up paths) can pre-seed keys.
    pub(crate) jwks: Mutex<Option<JwksCache>>,
}

impl OidcValidator {
    pub(crate) fn new(issuer: Option<&str>, client_id: Option<&str>, jwks_uri: Option<&str>) -> Result<Self, SsoError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| SsoError::ConfigInvalid(format!("failed to build SSO HTTP client: {e}")))?;
        Ok(Self {
            issuer: issuer.map(str::to_string),
            client_id: client_id.map(str::to_string),
            jwks_uri: jwks_uri.map(str::to_string),
            http,
            jwks: Mutex::new(None),
        })
    }

    /// Validate an RS256 JWT bearer token and extract the identity.
    pub(crate) async fn validate(&self, token: &str, mapping: &SsoAttributeMapping) -> Result<SsoIdentity, SsoError> {
        let header = decode_header(token).map_err(|e| SsoError::InvalidToken(format!("malformed JWT header: {e}")))?;
        if header.alg != Algorithm::RS256 {
            return Err(SsoError::InvalidToken(format!(
                "unsupported JWT algorithm `{:?}` (RS256 required)",
                header.alg
            )));
        }

        let key = self.select_key(header.kid.as_deref()).await?;
        let decoding_key = DecodingKey::from_rsa_components(&key.n, &key.e)
            .map_err(|e| SsoError::SignatureInvalid(format!("invalid RSA JWK components: {e}")))?;

        // Manual exp/iss/aud checks below produce distinct error variants.
        let mut validation = Validation::new(Algorithm::RS256);
        validation.required_spec_claims.clear();
        validation.validate_exp = false;
        validation.validate_aud = false;
        validation.leeway = 0;

        let token_data =
            decode::<serde_json::Value>(token, &decoding_key, &validation).map_err(|e| match e.kind() {
                jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                    SsoError::SignatureInvalid("RS256 signature does not match the JWKS key".to_string())
                }
                jsonwebtoken::errors::ErrorKind::ExpiredSignature => SsoError::Expired,
                other => SsoError::InvalidToken(format!("JWT validation failed: {other:?}")),
            })?;
        let claims = token_data.claims;

        // exp: reject when now > exp + leeway.
        match claims.get("exp") {
            Some(serde_json::Value::Number(n)) => {
                let exp = n
                    .as_i64()
                    .ok_or_else(|| SsoError::InvalidToken("exp claim is not an integer".into()))?;
                if chrono::Utc::now().timestamp() > exp + TOKEN_LEEWAY_SECS {
                    return Err(SsoError::Expired);
                }
            }
            Some(_) => return Err(SsoError::InvalidToken("exp claim is not a number".into())),
            None => return Err(SsoError::InvalidToken("missing exp claim".into())),
        }

        // iss: must equal the configured issuer when one is set.
        if let Some(expected) = self.issuer.as_deref() {
            let actual = claims.get("iss").and_then(|v| v.as_str());
            if actual != Some(expected) {
                return Err(SsoError::InvalidToken(format!(
                    "issuer mismatch: expected `{expected}`, got `{}`",
                    actual.unwrap_or("<missing>")
                )));
            }
        }

        // aud: must contain client_id (when set), as string or array.
        if let Some(client_id) = self.client_id.as_deref() {
            let aud_ok = match claims.get("aud") {
                Some(serde_json::Value::String(s)) => s == client_id,
                Some(serde_json::Value::Array(items)) => items.iter().any(|v| v.as_str() == Some(client_id)),
                _ => false,
            };
            if !aud_ok {
                return Err(SsoError::InvalidToken(format!(
                    "audience mismatch: token aud does not contain client_id `{client_id}`"
                )));
            }
        }

        // Subject via attribute_mapping.user_id claim name (default `sub`).
        let sub = claims
            .get(mapping.user_id.as_str())
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .ok_or_else(|| SsoError::InvalidToken(format!("missing subject claim `{}`", mapping.user_id)))?;

        Ok(build_identity(sub, &JsonClaims(&claims), mapping))
    }

    /// Select the JWKS key for `kid`, refreshing the cache once on a miss.
    async fn select_key(&self, kid: Option<&str>) -> Result<RsaJwk, SsoError> {
        match kid {
            Some(kid) => {
                if let Some(key) = self.cached_key(Some(kid), false) {
                    return Ok(key);
                }
                self.refresh_jwks().await?;
                self.cached_key(Some(kid), true)
                    .ok_or_else(|| SsoError::InvalidToken(format!("no JWKS key matches kid `{kid}`")))
            }
            None => {
                // Kidless tokens resolve only against an unambiguous single-key JWKS.
                if let Some(key) = self.cached_key(None, true) {
                    return Ok(key);
                }
                if self.cache_has_multiple_keys() {
                    return Err(SsoError::InvalidToken(
                        "JWT has no kid and the JWKS contains multiple keys".to_string(),
                    ));
                }
                self.refresh_jwks().await?;
                self.cached_key(None, true).ok_or_else(|| {
                    SsoError::InvalidToken(
                        "JWT has no kid and the JWKS does not resolve to exactly one key".to_string(),
                    )
                })
            }
        }
    }

    fn cache_has_multiple_keys(&self) -> bool {
        self.jwks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .is_some_and(|cache| cache.keys.len() > 1)
    }

    fn cached_key(&self, kid: Option<&str>, allow_stale: bool) -> Option<RsaJwk> {
        let guard = self.jwks.lock().unwrap_or_else(|p| p.into_inner());
        let cache = guard.as_ref()?;
        if !allow_stale && cache.fetched_at.elapsed() > JWKS_TTL {
            return None;
        }
        match kid {
            Some(kid) => cache.keys.get(kid).cloned(),
            // No kid in the header: usable only when the JWKS has a single key.
            None if cache.keys.len() == 1 => cache.keys.values().next().cloned(),
            None => None,
        }
    }

    async fn refresh_jwks(&self) -> Result<(), SsoError> {
        let uri = self.resolve_jwks_uri().await?;
        let keys = self.fetch_jwks(&uri).await?;
        let mut guard = self.jwks.lock().unwrap_or_else(|p| p.into_inner());
        *guard = Some(JwksCache {
            fetched_at: Instant::now(),
            keys,
        });
        Ok(())
    }

    /// Explicit `jwks_uri`, or discovery via `openidconnect` (cached ~10 min).
    async fn resolve_jwks_uri(&self) -> Result<String, SsoError> {
        if let Some(uri) = self.jwks_uri.as_deref() {
            return Ok(uri.to_string());
        }
        let issuer = self
            .issuer
            .clone()
            .ok_or_else(|| SsoError::ConfigInvalid("no jwks_uri and no issuer_url for OIDC discovery".into()))?;
        let issuer_url = openidconnect::IssuerUrl::new(issuer.clone())
            .map_err(|e| SsoError::ConfigInvalid(format!("invalid issuer_url `{issuer}`: {e}")))?;
        let metadata = openidconnect::core::CoreProviderMetadata::discover_async(issuer_url, &self.http)
            .await
            .map_err(|e| SsoError::DiscoveryFailure(format!("OIDC discovery for `{issuer}` failed: {e}")))?;
        Ok(metadata.jwks_uri().as_str().to_string())
    }

    async fn fetch_jwks(&self, uri: &str) -> Result<HashMap<String, RsaJwk>, SsoError> {
        let response = self
            .http
            .get(uri)
            .send()
            .await
            .map_err(|e| SsoError::DiscoveryFailure(format!("JWKS fetch from `{uri}` failed: {e}")))?;
        if !response.status().is_success() {
            return Err(SsoError::DiscoveryFailure(format!(
                "JWKS fetch from `{uri}` returned HTTP {}",
                response.status()
            )));
        }
        let body: serde_json::Value = response.json().await.map_err(|e| {
            SsoError::DiscoveryFailure(format!(
                "JWKS response from `{uri}` was not valid JSON: {e}"
            ))
        })?;
        let mut keys = HashMap::new();
        if let Some(items) = body.get("keys").and_then(|v| v.as_array()) {
            for item in items {
                if item.get("kty").and_then(|v| v.as_str()) != Some("RSA") {
                    continue;
                }
                let (Some(kid), Some(n), Some(e)) = (
                    item.get("kid").and_then(|v| v.as_str()),
                    item.get("n").and_then(|v| v.as_str()),
                    item.get("e").and_then(|v| v.as_str()),
                ) else {
                    continue;
                };
                keys.insert(
                    kid.to_string(),
                    RsaJwk {
                        n: n.to_string(),
                        e: e.to_string(),
                    },
                );
            }
        }
        Ok(keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_CERT: &str =
        include_str!("../../../../openspec/changes/enterprise-gateway/fixtures/test-rsa-cert.pem");

    // ── Minimal DER helpers to extract the RSA (n, e) from the fixture cert
    // at test time, so tests survive fixture regeneration. ──────────────────

    fn read_der_len(bytes: &[u8], pos: &mut usize) -> Option<usize> {
        let first = *bytes.get(*pos)?;
        *pos += 1;
        if first < 0x80 {
            return Some(first as usize);
        }
        let count = (first & 0x7f) as usize;
        if count == 0 || count > 4 {
            return None;
        }
        let mut len = 0usize;
        for _ in 0..count {
            len = (len << 8) | (*bytes.get(*pos)? as usize);
            *pos += 1;
        }
        Some(len)
    }

    /// Try to parse `content` (a SEQUENCE body) as an RSAPublicKey.
    fn try_rsa_pubkey(content: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        let mut pos = 0usize;
        if *content.get(pos)? != 0x02 {
            return None;
        }
        pos += 1;
        let n_len = read_der_len(content, &mut pos)?;
        let n_bytes = content.get(pos..pos + n_len)?;
        pos += n_len;
        if *content.get(pos)? != 0x02 {
            return None;
        }
        pos += 1;
        let e_len = read_der_len(content, &mut pos)?;
        if e_len == 0 || e_len > 5 {
            return None;
        }
        let e_bytes = content.get(pos..pos + e_len)?;
        // DER INTEGERs carry a leading 0x00 when the high bit is set.
        let n = n_bytes.strip_prefix(&[0u8][..]).unwrap_or(n_bytes);
        if n.len() < 128 {
            return None; // sanity: RSA-1024+
        }
        Some((n.to_vec(), e_bytes.to_vec()))
    }

    fn find_rsa_pubkey(der: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        for i in 0..der.len() {
            if der[i] != 0x30 {
                continue;
            }
            let mut pos = i + 1;
            let Some(len) = read_der_len(der, &mut pos) else {
                continue;
            };
            let Some(content) = der.get(pos..pos + len) else {
                continue;
            };
            if let Some(pair) = try_rsa_pubkey(content) {
                return Some(pair);
            }
        }
        None
    }

    fn b64url(bytes: &[u8]) -> String {
        saml_rs::binding::base64_encode(bytes)
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string()
    }

    /// RSA JWK of the fixture certificate (regeneration-safe).
    fn fixture_jwk() -> RsaJwk {
        let body: String = FIXTURE_CERT
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with("-----"))
            .collect();
        let der = saml_rs::binding::base64_decode(&body).expect("fixture cert base64");
        let (n, e) = find_rsa_pubkey(&der).expect("fixture cert RSA public key");
        RsaJwk {
            n: b64url(&n),
            e: b64url(&e),
        }
    }

    /// Test-only RSA key that is NOT the fixture IdP key (negative tests).
    const WRONG_KEY: &str = "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQDkSO3XoWdUd34W\nAPiAlWN5eL0f3FcC2AsYv9CcTG0g1YFu7L1NCmVcHqD1gQiYDmrjxVPJNVWhU1sC\n2E8kMiQdnb5lMVbYVK9T3a9zfJ36ZP+JO9fe6XYsJojgSuD8pwxpu1gTKPBdrBWk\n1vhibR3hYpJTXOK+IN/BHvgZYV+EYu9m+lIfcJEUeYO2jK8tFVjwLWbbA5zycO/4\nrWDbbRLEkxDyONkh0nOeLBJjR2OCTVtpBTuA04r+FPs5ZyzBMzxmhPEU99ikrgz9\nWYWJ4Oc7ws9szzXVMpD/PqkKOuwSxECt81dc6et13u9Xj8maiR0VsP7+ck7FfoNO\nao0/IhQVAgMBAAECggEAA42PBhgg/5OMhtMlCvtIPQ/AAcrwH781DQGPQZ9+40/v\nX8aXe6d5xGFFqAyGEbfHuhvMHgmSd5xQgk7TjICrRzq5R+HotB09TVTZ8jYyTz9b\nKsufpHyFtlIzNypzLft7mfmseT/d3ddbzuD5pK6GFIfwNxPvA36HfP36Zoq5bdoE\n0TNr+RjuYcB3vuMucwt04ki3skSiPV/N1enGq5WELVA/NJI6w5/62k82y/YelA2I\nYRNbqMsGK71Ga8kmjgAzoQtvZhiPD+LkKeUYhoS9v+E/Jo96zxzE2t8wQwYmXefy\nGcjVnWKzrbqb+FLubd21FqI3owgwCc2tzYOZVD7wAQKBgQD1lHbOzWRkBAXMrnVx\nsQjJcZQYB22VdBmdJnSkzWezR9q/mES2oYlAkUbfFnIIEWMG5H1de6WvgWEVfsTF\n0cr81ySkhPVl1h9RWr1/yoMR/f8fF75uVzyBIpn3vnrOEyhh1qEnmM3+4E1cI4Aq\nrq52C675OAvXKmuQNqRxnNcDFQKBgQDt+JpO/Hy+9qOHAVUl1exz86fepFGimO8d\nLq4MBvJbw+RcMG7HrsgTWq62BFI1wDKBCh5FYt/PwBrCU1aFRAx7e4hYOa7VFFeB\nNd6tf80zdDplFimImSxIK/E1Qhwg/wdJ05KWnOBs+mP43f/e+N7uO1/SQu463uji\nOo8uv1cNAQKBgCzxoNS0Lj1HpzAQdZn7BlqnmKzVHy8M8msaUJqgpOvgqJ4L5fdu\nlMnmTIwjdXcYh4EJbBAhwu7dxMDEVIrHnFitnx0k4CxlBZJEAw5SJ66xR3GPTOCw\nwnf3tynqCFuSkf9l4lR22KxerInCTYCCO5eLB9jAcxpLvyfDeFD6nTcJAoGAMcKy\nQaH6U9QvDaPxsh+xee2RRLUHfQCNv4RrUIiDVTz5G23lPEwH+kQUFGuC5UpzRRhg\njBHIyyBYeBoFFYjNM2T5dblaHaRLR/GDxrParM+5BjpEJRQidlT58zEHwL6TP5TG\nKkhThXY2QWvqfS19MEOqHcVxG05RVDz6g8Pu6AECgYEA8VTIJmN+N/+Rr7GxpuAh\nERIwJj57cyPx9YmL2EBAjSCoIKF/SFGoslN4SzVbTVOEQV3tv7gGSJszVa3sNpg2\nkQMBDbXVm5OI3U/iRw07IRcAy2vInvlClC7ZlVhEHhTvZRpB/r70jgiyXXeOTm6R\nPwQeSKbS7vCwbJccE+a6vqc=\n-----END PRIVATE KEY-----\n";

    fn fixture_key() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../openspec/changes/enterprise-gateway/fixtures/test-rsa-key.pem"
        );
        std::fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "test fixture key missing at {path}: {e}. Regenerate: \
                 cd openspec/changes/enterprise-gateway/fixtures && \
                 openssl genrsa -out test-rsa-key.pem 2048 && \
                 openssl req -new -x509 -key test-rsa-key.pem -out test-rsa-cert.pem \
                 -days 3650 -subj \"/CN=gateway-sso-test\""
            )
        })
    }

    fn sign_with(key_pem: &str, kid: Option<&str>, claims: &serde_json::Value) -> String {
        let key = jsonwebtoken::EncodingKey::from_rsa_pem(key_pem.as_bytes()).expect("RSA PEM");
        let mut header = jsonwebtoken::Header::new(Algorithm::RS256);
        header.kid = kid.map(str::to_string);
        jsonwebtoken::encode(&header, claims, &key).expect("encode JWT")
    }

    fn seeded_validator(issuer: Option<&str>, client_id: Option<&str>) -> OidcValidator {
        let validator = OidcValidator::new(issuer, client_id, Some("http://127.0.0.1:9/jwks")).expect("validator");
        seed_keys(&validator, vec![("fixture".to_string(), fixture_jwk())]);
        validator
    }

    fn seed_keys(validator: &OidcValidator, keys: Vec<(String, RsaJwk)>) {
        *validator.jwks.lock().unwrap_or_else(|p| p.into_inner()) = Some(JwksCache {
            fetched_at: Instant::now(),
            keys: keys.into_iter().collect(),
        });
    }

    fn default_mapping() -> SsoAttributeMapping {
        SsoAttributeMapping {
            custom: vec![gateway_config::schema::SsoCustomAttribute {
                sso_claim: "custom:team".to_string(),
                gateway_attribute: "team_id".to_string(),
            }],
            ..Default::default()
        }
    }

    fn full_claims(exp_offset: i64) -> serde_json::Value {
        serde_json::json!({
            "sub": "user-1",
            "iss": "https://idp.example.com",
            "aud": "gw-client",
            "exp": chrono::Utc::now().timestamp() + exp_offset,
            "email": "user@example.com",
            "name": "User One",
            "groups": ["Engineering", "Platform-Admins"],
            "department": "R&D",
            "job_title": "Engineer",
            "custom:team": "team-42",
        })
    }

    #[tokio::test]
    async fn valid_token_passes_with_full_identity() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let token = sign_with(&key, Some("fixture"), &full_claims(3600));
        let identity = validator
            .validate(&token, &default_mapping())
            .await
            .expect("valid token");
        assert_eq!(identity.sub, "user-1");
        assert_eq!(identity.email.as_deref(), Some("user@example.com"));
        assert_eq!(identity.name.as_deref(), Some("User One"));
        assert_eq!(identity.groups, vec!["Engineering", "Platform-Admins"]);
        assert_eq!(identity.department.as_deref(), Some("R&D"));
        assert_eq!(identity.job_title.as_deref(), Some("Engineer"));
        assert_eq!(
            identity.extra.get("team_id").map(String::as_str),
            Some("team-42")
        );
    }

    #[tokio::test]
    async fn custom_attribute_mapping_claim_names_are_honored() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let mapping = SsoAttributeMapping {
            user_id: "uid".to_string(),
            email: "mail".to_string(),
            name: "display".to_string(),
            groups: "roles".to_string(),
            department: "dept".to_string(),
            job_title: "title".to_string(),
            custom: vec![gateway_config::schema::SsoCustomAttribute {
                sso_claim: "team_claim".to_string(),
                gateway_attribute: "team_id".to_string(),
            }],
        };
        let claims = serde_json::json!({
            "uid": "u9",
            "iss": "https://idp.example.com",
            "aud": "gw-client",
            "exp": chrono::Utc::now().timestamp() + 3600,
            "mail": "u9@example.com",
            "display": "User Nine",
            "roles": ["Eng"],
            "dept": "Platform",
            "title": "SRE",
            "team_claim": "t-9",
        });
        let token = sign_with(&key, Some("fixture"), &claims);
        let identity = validator.validate(&token, &mapping).await.expect("valid");
        assert_eq!(identity.sub, "u9");
        assert_eq!(identity.email.as_deref(), Some("u9@example.com"));
        assert_eq!(identity.name.as_deref(), Some("User Nine"));
        assert_eq!(identity.groups, vec!["Eng"]);
        assert_eq!(identity.department.as_deref(), Some("Platform"));
        assert_eq!(identity.job_title.as_deref(), Some("SRE"));
        assert_eq!(
            identity.extra.get("team_id").map(String::as_str),
            Some("t-9")
        );
    }

    #[tokio::test]
    async fn token_signed_by_wrong_key_is_signature_invalid() {
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        // Signed by WRONG_KEY but carrying the fixture kid → picks fixture key.
        let token = sign_with(WRONG_KEY, Some("fixture"), &full_claims(3600));
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::SignatureInvalid(_)), "got {err:?}");
    }

    #[tokio::test]
    async fn tampered_signature_is_signature_invalid() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let token = sign_with(&key, Some("fixture"), &full_claims(3600));
        let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
        let sig = parts[2].clone();
        let mut chars: Vec<char> = sig.chars().collect();
        let mid = chars.len() / 2;
        chars[mid] = if chars[mid] == 'A' { 'B' } else { 'A' };
        parts[2] = chars.into_iter().collect();
        let tampered = parts.join(".");
        let err = validator
            .validate(&tampered, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::SignatureInvalid(_)), "got {err:?}");
    }

    #[tokio::test]
    async fn issuer_mismatch_is_invalid_token() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://expected.example.com"), Some("gw-client"));
        let token = sign_with(&key, Some("fixture"), &full_claims(3600)); // iss: idp.example.com
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::InvalidToken(_)), "got {err:?}");
        assert!(err.to_string().contains("issuer mismatch"), "got {err}");
    }

    #[tokio::test]
    async fn audience_string_and_array_both_accepted() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));

        let as_string = full_claims(3600);
        let token = sign_with(&key, Some("fixture"), &as_string);
        validator
            .validate(&token, &default_mapping())
            .await
            .expect("aud string");

        let as_array = serde_json::json!({
            "sub": "user-1",
            "iss": "https://idp.example.com",
            "aud": ["other", "gw-client"],
            "exp": chrono::Utc::now().timestamp() + 3600,
        });
        let token = sign_with(&key, Some("fixture"), &as_array);
        validator
            .validate(&token, &default_mapping())
            .await
            .expect("aud array");
    }

    #[tokio::test]
    async fn audience_mismatch_is_invalid_token() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let claims = serde_json::json!({
            "sub": "user-1",
            "iss": "https://idp.example.com",
            "aud": "someone-else",
            "exp": chrono::Utc::now().timestamp() + 3600,
        });
        let token = sign_with(&key, Some("fixture"), &claims);
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::InvalidToken(_)), "got {err:?}");
        assert!(err.to_string().contains("audience mismatch"), "got {err}");
    }

    #[tokio::test]
    async fn missing_client_id_skips_audience_check() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), None);
        let claims = serde_json::json!({
            "sub": "user-1",
            "iss": "https://idp.example.com",
            "exp": chrono::Utc::now().timestamp() + 3600,
        });
        let token = sign_with(&key, Some("fixture"), &claims);
        validator
            .validate(&token, &default_mapping())
            .await
            .expect("no aud check");
    }

    #[tokio::test]
    async fn expired_token_is_expired() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let token = sign_with(&key, Some("fixture"), &full_claims(-3600));
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::Expired), "got {err:?}");
    }

    #[tokio::test]
    async fn missing_subject_claim_is_invalid_token() {
        let key = fixture_key();
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let claims = serde_json::json!({
            "iss": "https://idp.example.com",
            "aud": "gw-client",
            "exp": chrono::Utc::now().timestamp() + 3600,
        });
        let token = sign_with(&key, Some("fixture"), &claims);
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::InvalidToken(_)), "got {err:?}");
        assert!(err.to_string().contains("subject"), "got {err}");
    }

    #[tokio::test]
    async fn non_rs256_algorithm_is_rejected() {
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let key = jsonwebtoken::EncodingKey::from_secret(b"test-secret");
        let header = jsonwebtoken::Header::new(Algorithm::HS256);
        let claims = full_claims(3600);
        let token = jsonwebtoken::encode(&header, &claims, &key).expect("encode HS256");
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::InvalidToken(_)), "got {err:?}");
        assert!(err.to_string().contains("RS256"), "got {err}");
    }

    #[tokio::test]
    async fn malformed_token_is_invalid_token() {
        let validator = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        for bad in ["", "abc", "a.b", "a..c", "not.a.jwt.at.all.x"] {
            let err = validator
                .validate(bad, &default_mapping())
                .await
                .unwrap_err();
            assert!(
                matches!(err, SsoError::InvalidToken(_)),
                "input {bad:?} → {err:?}"
            );
        }
    }

    #[tokio::test]
    async fn unknown_kid_with_unreachable_jwks_is_discovery_failure() {
        let validator = OidcValidator::new(
            Some("https://idp.example.com"),
            Some("gw-client"),
            Some("http://127.0.0.1:9/jwks"),
        )
        .expect("validator");
        // Cache empty → refresh attempted → connection refused.
        let key = fixture_key();
        let token = sign_with(&key, Some("unknown-kid"), &full_claims(3600));
        let err = validator
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::DiscoveryFailure(_)), "got {err:?}");
    }

    #[tokio::test]
    async fn kidless_token_uses_single_key_but_fails_with_multiple() {
        let key = fixture_key();
        let single = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let token = sign_with(&key, None, &full_claims(3600));
        single
            .validate(&token, &default_mapping())
            .await
            .expect("single key");

        let multi = seeded_validator(Some("https://idp.example.com"), Some("gw-client"));
        let jwk = fixture_jwk();
        seed_keys(
            &multi,
            vec![
                ("fixture".to_string(), jwk.clone()),
                ("other".to_string(), jwk),
            ],
        );
        let err = multi
            .validate(&token, &default_mapping())
            .await
            .unwrap_err();
        assert!(matches!(err, SsoError::InvalidToken(_)), "got {err:?}");
    }
}
