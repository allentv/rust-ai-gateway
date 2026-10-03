//! SAML 2.0 HTTP-POST response validation via `saml-rs` 0.5.0.
//!
//! `validate_saml_response` feeds the base64 `SAMLResponse` to
//! `ServiceProvider::parse_unsolicited_login_response` (IdP-initiated /
//! unsolicited flow), which enforces: status success, XML-DSig assertion
//! signature against the IdP signing certificates, destination/recipient
//! against the SP ACS, audience against the SP entity ID (when
//! `SamlConfig.entity_id` is set), Conditions/SubjectConfirmation time windows
//! (60s clock skew), and rejects non-empty `InResponseTo` (unsolicited).
//!
//! # Trust model and known gaps (see agent report)
//! - `SamlConfig.certificate` (PEM) is REQUIRED: it is embedded as the IdP
//!   signing certificate used to verify response signatures. A
//!   metadata-URL-only configuration cannot be validated synchronously from
//!   [`SsoService::new`]; fetch metadata at startup and use
//!   `SsoService::with_saml_metadata`.
//! - With certificate-only config, the assertion issuer is NOT pinned (the
//!   IdP entity ID is unknown until metadata is fetched). The metadata-XML
//!   path pins it.
//! - `SamlConfig` has no ACS URL field; responses are validated against
//!   [`DEFAULT_SAML_ACS_URL`]. Real deployments need this added to config.

use super::mapping::{ClaimSource, build_identity};
use super::{SsoError, SsoIdentity};
use gateway_config::schema::{SamlConfig, SsoAttributeMapping};
use saml_rs::SsoSession;
use saml_rs::raw::metadata::{Endpoint, SpMetadataConfig};
use saml_rs::raw::{Binding, EntitySetting, HttpRequest, IdentityProvider, ServiceProvider};

/// Default Assertion Consumer Service URL checked against the response
/// `Destination`/`Recipient`. CONFIG GAP: `SamlConfig` has no ACS URL field;
/// wave 3 should add one and thread it through here.
pub const DEFAULT_SAML_ACS_URL: &str = "https://gateway.local/saml/acs";
/// Placeholder SP entity ID when `SamlConfig.entity_id` is unset (audience
/// validation is skipped in that case).
const SP_ENTITY_ID_FALLBACK: &str = "urn:tributary:saml:sp";
/// Clock skew applied to SAML time windows. saml-rs ADDS these drift values
/// to the assertion bounds, so a ±60s tolerance is expressed as
/// (NotBefore − 60s, NotOnOrAfter + 60s).
const CLOCK_SKEW_MS: (i64, i64) = (-60_000, 60_000);
const POST_BINDING_URN: &str = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST";

#[derive(Debug)]
pub(crate) struct SamlValidator {
    sp: ServiceProvider,
    idp: IdentityProvider,
    mapping: SsoAttributeMapping,
}

impl SamlValidator {
    /// Build from config: requires `saml.certificate`; synthesizes IdP
    /// metadata XML embedding the pinned certificate.
    pub(crate) fn new(saml: &SamlConfig, mapping: &SsoAttributeMapping) -> Result<Self, SsoError> {
        let cert = saml
            .certificate
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .ok_or_else(|| {
                SsoError::ConfigInvalid(
                    "SAML validation requires saml.certificate (IdP signing certificate PEM); \
                     metadata_url-only configuration cannot be validated synchronously — fetch \
                     IdP metadata at startup and use SsoService::with_saml_metadata"
                        .to_string(),
                )
            })?;
        let idp_xml = synthesize_idp_metadata(cert, saml.sso_url.as_deref());
        Self::from_parts(saml.entity_id.as_deref(), &idp_xml, mapping)
    }

    /// Build from IdP metadata XML fetched by the caller (metadata_url path).
    /// The metadata's signing certificates are trusted for response signature
    /// verification; metadata transport security is the caller's concern.
    pub(crate) fn with_metadata(
        saml: &SamlConfig,
        metadata_xml: &str,
        mapping: &SsoAttributeMapping,
    ) -> Result<Self, SsoError> {
        if metadata_xml.trim().is_empty() {
            return Err(SsoError::ConfigInvalid(
                "empty IdP metadata XML".to_string(),
            ));
        }
        Self::from_parts(saml.entity_id.as_deref(), metadata_xml, mapping)
    }

    fn from_parts(entity_id: Option<&str>, idp_xml: &str, mapping: &SsoAttributeMapping) -> Result<Self, SsoError> {
        let idp = IdentityProvider::from_metadata(idp_xml, EntitySetting::default())
            .map_err(|e| SsoError::ConfigInvalid(format!("failed to load IdP metadata: {e}")))?;

        let sp_entity = entity_id.unwrap_or(SP_ENTITY_ID_FALLBACK).to_string();
        let raw_sp_config = SpMetadataConfig {
            entity_id: sp_entity,
            want_assertions_signed: true,
            assertion_consumer_service: vec![Endpoint::new(Binding::Post, DEFAULT_SAML_ACS_URL)],
            ..Default::default()
        };
        let mut sp_setting = EntitySetting::default();
        // Audience is checked only when the operator pinned an SP entity ID.
        sp_setting.validate_audience = entity_id.is_some();
        sp_setting.clock_drifts = CLOCK_SKEW_MS;
        let sp = ServiceProvider::from_config(&raw_sp_config, sp_setting)
            .map_err(|e| SsoError::ConfigInvalid(format!("failed to build SAML SP config: {e}")))?;

        Ok(Self {
            sp,
            idp,
            mapping: mapping.clone(),
        })
    }

    /// Validate a base64 SAML Response (HTTP-POST binding) and extract the
    /// identity: NameID → `sub`, assertion attributes → mapped claims.
    pub(crate) fn validate(&self, saml_response_b64: &str) -> Result<SsoIdentity, SsoError> {
        let b64 = saml_response_b64.trim();
        if b64.is_empty() {
            return Err(SsoError::AssertionInvalid("empty SAMLResponse".to_string()));
        }
        let request = HttpRequest::post(vec![("SAMLResponse".to_string(), b64.to_string())]);
        let flow = self
            .sp
            .parse_unsolicited_login_response(&self.idp, Binding::Post, &request)
            .map_err(|e| SsoError::AssertionInvalid(e.to_string()))?;
        let session = SsoSession::try_from(flow).map_err(|e| SsoError::AssertionInvalid(e.to_string()))?;

        let sub = session.name_id().value().trim().to_string();
        if sub.is_empty() {
            return Err(SsoError::AssertionInvalid(
                "assertion has no NameID subject".to_string(),
            ));
        }
        let source = SamlClaims(&session);
        Ok(build_identity(sub, &source, &self.mapping))
    }
}

/// SAML attribute claim source: exact `Name` match against attribute names.
struct SamlClaims<'a>(&'a SsoSession);

impl ClaimSource for SamlClaims<'_> {
    fn single(&self, name: &str) -> Option<String> {
        self.0
            .attributes()
            .as_slice()
            .iter()
            .find(|a| a.name() == name)
            .and_then(|a| a.values().first())
            .map(|v| v.as_str().to_string())
    }

    fn multi(&self, name: &str) -> Vec<String> {
        self.0
            .attributes()
            .as_slice()
            .iter()
            .filter(|a| a.name() == name)
            .flat_map(|a| a.values().iter().map(|v| v.as_str().to_string()))
            .collect()
    }
}

/// Minimal XML attribute escaper for synthesized metadata.
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Strip PEM armor, returning the concatenated base64 body.
fn strip_pem_armor(pem: &str) -> String {
    pem.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("-----"))
        .collect()
}

/// Synthesize IdP metadata XML embedding the pinned signing certificate.
///
/// No `entityID` attribute is emitted: with certificate-only config the real
/// IdP entity ID is unknown, and a placeholder would make saml-rs's issuer
/// check reject every real response. Omitting it skips issuer pinning (see
/// module docs).
fn synthesize_idp_metadata(cert_pem: &str, sso_url: Option<&str>) -> String {
    let cert_b64 = strip_pem_armor(cert_pem);
    let sso_service = match sso_url.map(str::trim).filter(|u| !u.is_empty()) {
        Some(url) => format!(
            "<md:SingleSignOnService Binding=\"{POST_BINDING_URN}\" Location=\"{}\"/>",
            xml_escape(url)
        ),
        None => String::new(),
    };
    format!(
        "<md:EntityDescriptor xmlns:md=\"urn:oasis:names:tc:SAML:2.0:metadata\" \
         xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">\
         <md:IDPSSODescriptor protocolSupportEnumeration=\"urn:oasis:names:tc:SAML:2.0:protocol\">\
         <md:KeyDescriptor use=\"signing\"><ds:KeyInfo><ds:X509Data>\
         <ds:X509Certificate>{cert_b64}</ds:X509Certificate>\
         </ds:X509Data></ds:KeyInfo></md:KeyDescriptor>{sso_service}\
         </md:IDPSSODescriptor></md:EntityDescriptor>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use saml_rs::raw::metadata::IdpMetadataConfig;
    use saml_rs::raw::{LoginResponseOptions, User};
    use saml_rs::template::{LoginResponseAttribute, LoginResponseTemplate};

    const FIXTURE_CERT: &str =
        include_str!("../../../../openspec/changes/enterprise-gateway/fixtures/test-rsa-cert.pem");

    /// Test-only RSA key/cert pair that is NOT the fixture IdP pair.
    const WRONG_KEY: &str = "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQDkSO3XoWdUd34W\nAPiAlWN5eL0f3FcC2AsYv9CcTG0g1YFu7L1NCmVcHqD1gQiYDmrjxVPJNVWhU1sC\n2E8kMiQdnb5lMVbYVK9T3a9zfJ36ZP+JO9fe6XYsJojgSuD8pwxpu1gTKPBdrBWk\n1vhibR3hYpJTXOK+IN/BHvgZYV+EYu9m+lIfcJEUeYO2jK8tFVjwLWbbA5zycO/4\nrWDbbRLEkxDyONkh0nOeLBJjR2OCTVtpBTuA04r+FPs5ZyzBMzxmhPEU99ikrgz9\nWYWJ4Oc7ws9szzXVMpD/PqkKOuwSxECt81dc6et13u9Xj8maiR0VsP7+ck7FfoNO\nao0/IhQVAgMBAAECggEAA42PBhgg/5OMhtMlCvtIPQ/AAcrwH781DQGPQZ9+40/v\nX8aXe6d5xGFFqAyGEbfHuhvMHgmSd5xQgk7TjICrRzq5R+HotB09TVTZ8jYyTz9b\nKsufpHyFtlIzNypzLft7mfmseT/d3ddbzuD5pK6GFIfwNxPvA36HfP36Zoq5bdoE\n0TNr+RjuYcB3vuMucwt04ki3skSiPV/N1enGq5WELVA/NJI6w5/62k82y/YelA2I\nYRNbqMsGK71Ga8kmjgAzoQtvZhiPD+LkKeUYhoS9v+E/Jo96zxzE2t8wQwYmXefy\nGcjVnWKzrbqb+FLubd21FqI3owgwCc2tzYOZVD7wAQKBgQD1lHbOzWRkBAXMrnVx\nsQjJcZQYB22VdBmdJnSkzWezR9q/mES2oYlAkUbfFnIIEWMG5H1de6WvgWEVfsTF\n0cr81ySkhPVl1h9RWr1/yoMR/f8fF75uVzyBIpn3vnrOEyhh1qEnmM3+4E1cI4Aq\nrq52C675OAvXKmuQNqRxnNcDFQKBgQDt+JpO/Hy+9qOHAVUl1exz86fepFGimO8d\nLq4MBvJbw+RcMG7HrsgTWq62BFI1wDKBCh5FYt/PwBrCU1aFRAx7e4hYOa7VFFeB\nNd6tf80zdDplFimImSxIK/E1Qhwg/wdJ05KWnOBs+mP43f/e+N7uO1/SQu463uji\nOo8uv1cNAQKBgCzxoNS0Lj1HpzAQdZn7BlqnmKzVHy8M8msaUJqgpOvgqJ4L5fdu\nlMnmTIwjdXcYh4EJbBAhwu7dxMDEVIrHnFitnx0k4CxlBZJEAw5SJ66xR3GPTOCw\nwnf3tynqCFuSkf9l4lR22KxerInCTYCCO5eLB9jAcxpLvyfDeFD6nTcJAoGAMcKy\nQaH6U9QvDaPxsh+xee2RRLUHfQCNv4RrUIiDVTz5G23lPEwH+kQUFGuC5UpzRRhg\njBHIyyBYeBoFFYjNM2T5dblaHaRLR/GDxrParM+5BjpEJRQidlT58zEHwL6TP5TG\nKkhThXY2QWvqfS19MEOqHcVxG05RVDz6g8Pu6AECgYEA8VTIJmN+N/+Rr7GxpuAh\nERIwJj57cyPx9YmL2EBAjSCoIKF/SFGoslN4SzVbTVOEQV3tv7gGSJszVa3sNpg2\nkQMBDbXVm5OI3U/iRw07IRcAy2vInvlClC7ZlVhEHhTvZRpB/r70jgiyXXeOTm6R\nPwQeSKbS7vCwbJccE+a6vqc=\n-----END PRIVATE KEY-----\n";
    const WRONG_CERT: &str = "-----BEGIN CERTIFICATE-----\nMIIDGTCCAgGgAwIBAgIUGU57MWzdwBGnTTc12uEQem6sQTMwDQYJKoZIhvcNAQEL\nBQAwHDEaMBgGA1UEAwwRZ2F0ZXdheS1zc28td3JvbmcwHhcNMjYxMDAzMDk1MTAy\nWhcNMzYwOTMwMDk1MTAyWjAcMRowGAYDVQQDDBFnYXRld2F5LXNzby13cm9uZzCC\nASIwDQYJKoZIhvcNAQEBBQADggEPADCCAQoCggEBAORI7dehZ1R3fhYA+ICVY3l4\nvR/cVwLYCxi/0JxMbSDVgW7svU0KZVweoPWBCJgOauPFU8k1VaFTWwLYTyQyJB2d\nvmUxVthUr1Pdr3N8nfpk/4k7197pdiwmiOBK4PynDGm7WBMo8F2sFaTW+GJtHeFi\nklNc4r4g38Ee+BlhX4Ri72b6Uh9wkRR5g7aMry0VWPAtZtsDnPJw7/itYNttEsST\nEPI42SHSc54sEmNHY4JNW2kFO4DTiv4U+zlnLMEzPGaE8RT32KSuDP1ZhYng5zvC\nz2zPNdUykP8+qQo67BLEQK3zV1zp63Xe71ePyZqJHRWw/v5yTsV+g05qjT8iFBUC\nAwEAAaNTMFEwHQYDVR0OBBYEFMpKUnkzwl/R2HyXMY5c+SJKRDQhMB8GA1UdIwQY\nMBaAFMpKUnkzwl/R2HyXMY5c+SJKRDQhMA8GA1UdEwEB/wQFMAMBAf8wDQYJKoZI\nhvcNAQELBQADggEBAMhZ2JFUOBeN/pR3BQhNNIpMEfKb2eVxqbQF7D2NKdSdDvh1\nw9iXiOMkYSFPb5y0km0dwryqKYCIozeOHcQPqwQ4kYxIrTNOQ4RFXun0jqbfl1ij\nXahHxfdWz2LHw0KFMVQfdEH/YlnTCXBl8LtpaS0cwdQZWPDCdsTU9rVy4BnyIbMX\nqwSRfDZ76Deje7B2pqyLTDIoj35Epg6nNSm0QWQXlvNZzVOwTuk+MrLGLfNaKjZk\n5hBAJ1I+yE6gJ/0DhhFZyQiTCe8ic6fqqFe1T1qfqkVeMSNUfLLMHvPNF+OLm6aI\nl43hkNT7xe9+bHtYCEBUIQWrp/piLCzpNmfafhk=\n-----END CERTIFICATE-----\n";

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

    struct SignInput<'a> {
        name_id: &'a str,
        /// (SAML attribute Name, value tag, value); tag unique per entry.
        attributes: &'a [(&'a str, &'a str, &'a str)],
        audience_entity: &'a str,
        in_response_to: Option<&'a str>,
        key_pem: String,
        cert_pem: String,
    }

    /// Generate a signed SAMLResponse (POST binding, base64) with the raw
    /// saml-rs IdP surface.
    fn sign_response(input: &SignInput<'_>) -> String {
        let template_attributes = input
            .attributes
            .iter()
            .map(|(name, tag, _)| LoginResponseAttribute {
                name: name.to_string(),
                name_format: "urn:oasis:names:tc:SAML:2.0:attrname-format:basic".to_string(),
                value_xsi_type: "xs:string".to_string(),
                value_tag: tag.to_string(),
                value_xmlns_xs: None,
                value_xmlns_xsi: None,
            })
            .collect::<Vec<_>>();
        let user_attributes = input
            .attributes
            .iter()
            .map(|(_, tag, value)| (tag.to_string(), value.to_string()))
            .collect::<Vec<_>>();

        let mut idp_setting = EntitySetting::default();
        idp_setting.private_key = Some(input.key_pem.clone());
        idp_setting.signing_cert = Some(input.cert_pem.clone());
        idp_setting.login_response_template = Some(LoginResponseTemplate {
            context: None,
            attributes: template_attributes,
        });
        let idp = IdentityProvider::from_config(
            &IdpMetadataConfig {
                entity_id: "https://idp.test/metadata".to_string(),
                signing_certs: vec![strip_pem_armor(&input.cert_pem)],
                single_sign_on_service: vec![Endpoint::new(Binding::Post, "https://idp.test/sso")],
                ..Default::default()
            },
            idp_setting,
        )
        .expect("test IdP");

        let sp = ServiceProvider::from_config(
            &SpMetadataConfig {
                entity_id: input.audience_entity.to_string(),
                want_assertions_signed: true,
                assertion_consumer_service: vec![Endpoint::new(Binding::Post, DEFAULT_SAML_ACS_URL)],
                ..Default::default()
            },
            EntitySetting::default(),
        )
        .expect("test SP");

        let user = User {
            name_id: input.name_id.to_string(),
            attributes: user_attributes,
            session_index: None,
        };
        let options = LoginResponseOptions {
            in_response_to: input.in_response_to,
            ..Default::default()
        };
        let ctx = idp
            .create_login_response(&sp, Binding::Post, &user, &options)
            .expect("create login response");
        ctx.context
    }

    fn fixture_sign_input<'a>(name_id: &'a str, attributes: &'a [(&'a str, &'a str, &'a str)]) -> SignInput<'a> {
        SignInput {
            name_id,
            attributes,
            audience_entity: "urn:gateway:sp",
            in_response_to: None,
            key_pem: fixture_key(),
            cert_pem: FIXTURE_CERT.to_string(),
        }
    }

    fn validator_with_mapping(cert_pem: &str, entity_id: Option<&str>, mapping: SsoAttributeMapping) -> SamlValidator {
        let config = SamlConfig {
            certificate: Some(cert_pem.to_string()),
            entity_id: entity_id.map(str::to_string),
            sso_url: Some("https://idp.test/sso".to_string()),
            ..Default::default()
        };
        SamlValidator::new(&config, &mapping).expect("validator")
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

    #[test]
    fn valid_signed_assertion_maps_identity() {
        let mapping = default_mapping();
        let validator = validator_with_mapping(FIXTURE_CERT, Some("urn:gateway:sp"), mapping);
        let key = fixture_key();
        let response = sign_response(&SignInput {
            name_id: "alice@example.com",
            attributes: &[
                ("email", "email", "alice@example.com"),
                ("groups", "grp0", "Engineering"),
                ("groups", "grp1", "Platform-Admins"),
                ("department", "dept", "R&D"),
                ("job_title", "title", "Engineer"),
                ("custom:team", "team", "team-42"),
            ],
            audience_entity: "urn:gateway:sp",
            in_response_to: None,
            key_pem: key,
            cert_pem: FIXTURE_CERT.to_string(),
        });

        let identity = validator
            .validate(&response)
            .expect("valid signed assertion");
        assert_eq!(identity.sub, "alice@example.com");
        assert_eq!(identity.email.as_deref(), Some("alice@example.com"));
        assert_eq!(identity.groups, vec!["Engineering", "Platform-Admins"]);
        assert_eq!(identity.department.as_deref(), Some("R&D"));
        assert_eq!(identity.job_title.as_deref(), Some("Engineer"));
        assert_eq!(
            identity.extra.get("team_id").map(String::as_str),
            Some("team-42")
        );
    }

    #[test]
    fn nameid_is_sub_without_attribute_claims() {
        let validator = validator_with_mapping(
            FIXTURE_CERT,
            Some("urn:gateway:sp"),
            SsoAttributeMapping::default(),
        );
        let response = sign_response(&fixture_sign_input("bob@example.com", &[]));
        let identity = validator.validate(&response).expect("valid assertion");
        assert_eq!(identity.sub, "bob@example.com");
        assert!(identity.email.is_none());
        assert!(identity.groups.is_empty());
        assert!(identity.department.is_none());
        assert!(identity.job_title.is_none());
        assert!(identity.extra.is_empty());
    }

    #[test]
    fn wrong_signing_pair_is_rejected() {
        // Response signed by the WRONG key/cert; validator pins the fixture cert.
        let validator = validator_with_mapping(FIXTURE_CERT, Some("urn:gateway:sp"), default_mapping());
        let response = sign_response(&SignInput {
            name_id: "alice@example.com",
            attributes: &[("email", "email", "alice@example.com")],
            audience_entity: "urn:gateway:sp",
            in_response_to: None,
            key_pem: WRONG_KEY.to_string(),
            cert_pem: WRONG_CERT.to_string(),
        });
        let err = validator.validate(&response).unwrap_err();
        assert!(matches!(err, SsoError::AssertionInvalid(_)), "got {err:?}");
    }

    #[test]
    fn unsigned_response_is_rejected() {
        let validator = validator_with_mapping(FIXTURE_CERT, Some("urn:gateway:sp"), default_mapping());
        let key = fixture_key();
        let response = sign_response(&SignInput {
            name_id: "alice@example.com",
            attributes: &[],
            audience_entity: "urn:gateway:sp",
            in_response_to: None,
            key_pem: key,
            cert_pem: FIXTURE_CERT.to_string(),
        });
        // Strip the enveloped <ds:Signature> block and re-encode.
        let xml = String::from_utf8(saml_rs::binding::base64_decode(response.trim()).expect("b64")).expect("utf8");
        let stripped = match (xml.find("<ds:Signature"), xml.find("</ds:Signature>")) {
            (Some(start), Some(end)) => format!("{}{}", &xml[..start], &xml[end + "</ds:Signature>".len()..]),
            _ => panic!("expected an embedded signature in generated response"),
        };
        let reencoded = saml_rs::binding::base64_encode(stripped.as_bytes());
        let err = validator.validate(&reencoded).unwrap_err();
        assert!(matches!(err, SsoError::AssertionInvalid(_)), "got {err:?}");
    }

    #[test]
    fn audience_mismatch_is_rejected() {
        let validator = validator_with_mapping(FIXTURE_CERT, Some("urn:gateway:sp"), default_mapping());
        let key = fixture_key();
        let response = sign_response(&SignInput {
            name_id: "alice@example.com",
            attributes: &[],
            audience_entity: "https://evil.example.com/metadata",
            in_response_to: None,
            key_pem: key,
            cert_pem: FIXTURE_CERT.to_string(),
        });
        let err = validator.validate(&response).unwrap_err();
        assert!(matches!(err, SsoError::AssertionInvalid(_)), "got {err:?}");
    }

    #[test]
    fn audience_not_checked_when_entity_id_unset() {
        let validator = validator_with_mapping(FIXTURE_CERT, None, default_mapping());
        let key = fixture_key();
        let response = sign_response(&SignInput {
            name_id: "alice@example.com",
            attributes: &[],
            audience_entity: "https://any.example.com/metadata",
            in_response_to: None,
            key_pem: key,
            cert_pem: FIXTURE_CERT.to_string(),
        });
        validator.validate(&response).expect("audience skipped");
    }

    #[test]
    fn non_empty_in_response_to_is_rejected_for_unsolicited() {
        let validator = validator_with_mapping(FIXTURE_CERT, Some("urn:gateway:sp"), default_mapping());
        let key = fixture_key();
        let response = sign_response(&SignInput {
            name_id: "alice@example.com",
            attributes: &[],
            audience_entity: "urn:gateway:sp",
            in_response_to: Some("_r1"),
            key_pem: key,
            cert_pem: FIXTURE_CERT.to_string(),
        });
        let err = validator.validate(&response).unwrap_err();
        assert!(matches!(err, SsoError::AssertionInvalid(_)), "got {err:?}");
    }

    #[test]
    fn expired_conditions_are_rejected() {
        // Negative clock drift pushes the assertion's NotOnOrAfter into the past.
        let idp = IdentityProvider::from_metadata(
            &synthesize_idp_metadata(FIXTURE_CERT, Some("https://idp.test/sso")),
            EntitySetting::default(),
        )
        .expect("idp");
        let raw_sp_config = SpMetadataConfig {
            entity_id: "urn:gateway:sp".to_string(),
            want_assertions_signed: true,
            assertion_consumer_service: vec![Endpoint::new(Binding::Post, DEFAULT_SAML_ACS_URL)],
            ..Default::default()
        };
        let mut sp_setting = EntitySetting::default();
        sp_setting.validate_audience = true;
        sp_setting.clock_drifts = (-400_000, -400_000); // -400s: window ends before now
        let sp = ServiceProvider::from_config(&raw_sp_config, sp_setting).expect("sp");
        let validator = SamlValidator {
            sp,
            idp,
            mapping: default_mapping(),
        };
        let response = sign_response(&fixture_sign_input("alice@example.com", &[]));
        let err = validator.validate(&response).unwrap_err();
        assert!(matches!(err, SsoError::AssertionInvalid(_)), "got {err:?}");
    }

    #[test]
    fn empty_response_is_rejected() {
        let validator = validator_with_mapping(FIXTURE_CERT, None, default_mapping());
        for bad in ["", "   "] {
            let err = validator.validate(bad).unwrap_err();
            assert!(matches!(err, SsoError::AssertionInvalid(_)), "got {err:?}");
        }
    }

    #[test]
    fn config_without_certificate_is_config_invalid() {
        let config = SamlConfig {
            entity_id: Some("urn:gateway:sp".to_string()),
            ..Default::default()
        };
        let err = SamlValidator::new(&config, &default_mapping()).unwrap_err();
        assert!(matches!(err, SsoError::ConfigInvalid(_)), "got {err:?}");
        assert!(err.to_string().contains("certificate"), "got {err}");
    }

    #[test]
    fn with_metadata_accepts_fetched_idp_metadata() {
        let metadata = format!(
            "<md:EntityDescriptor xmlns:md=\"urn:oasis:names:tc:SAML:2.0:metadata\" \
             entityID=\"https://idp.test/metadata\">\
             <md:IDPSSODescriptor protocolSupportEnumeration=\"urn:oasis:names:tc:SAML:2.0:protocol\">\
             <md:KeyDescriptor use=\"signing\"><ds:KeyInfo xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">\
             <ds:X509Data><ds:X509Certificate>{}</ds:X509Certificate></ds:X509Data>\
             </ds:KeyInfo></md:KeyDescriptor>\
             <md:SingleSignOnService Binding=\"{POST_BINDING_URN}\" Location=\"https://idp.test/sso\"/>\
             </md:IDPSSODescriptor></md:EntityDescriptor>",
            strip_pem_armor(FIXTURE_CERT)
        );
        let config = SamlConfig {
            certificate: Some(FIXTURE_CERT.to_string()),
            entity_id: Some("urn:gateway:sp".to_string()),
            ..Default::default()
        };
        let validator = SamlValidator::with_metadata(&config, &metadata, &default_mapping()).expect("validator");
        // Metadata pins the IdP entity ID: issuer check now active.
        let response = sign_response(&fixture_sign_input("alice@example.com", &[]));
        let identity = validator.validate(&response).expect("valid via metadata");
        assert_eq!(identity.sub, "alice@example.com");
    }
}
