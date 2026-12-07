use super::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ed25519_dalek::{Signer, SigningKey};
use pureportal_billing::{CredentialStore, PublicLicenceKey, StoredLicence};
use serde_json::json;

const NOW: i64 = 1_800_000_000;
const KID: &str = "test-dragabyte";

fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[11; 32])
}

fn token(exp: i64) -> String {
    let header = json!({ "alg": "EdDSA", "typ": "pp-licence+jwt", "kid": KID });
    let claims = json!({
        "iss": hub_url(),
        "aud": SLUG,
        "sub": "hld_test",
        "plan": "plus",
        "ent": ["duplicates", "snapshots.compare", "scans.scheduled", "reports.export", "cleanup.rules"],
        "lim": {},
        "src": "purchase",
        "ch": "web",
        "paid_through": null,
        "iat": exp - 86_400,
        "nbf": exp - 86_400,
        "exp": exp,
        "jti": "lt_test",
    });
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let signature = signing_key().sign(signed.as_bytes());
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

fn client(directory: &tempfile::TempDir, token: Option<String>) -> LicenceClient {
    let store = Arc::new(FileCredentialStore::in_data_dir(directory.path()));
    if let Some(token) = token {
        store
            .save(&StoredLicence {
                holder_id: "hld_test".into(),
                credential: "credential".into(),
                token: Some(token),
            })
            .unwrap();
    }
    let mut config = LicenceClientConfig::new(
        catalog::app(SLUG).unwrap(),
        "Test PC",
        Channel::Web,
        Environment::Test,
        store,
    )
    .unwrap();
    config.hub = HubClient::new(hub_url()).unwrap();
    config.keys = vec![PublicLicenceKey {
        kty: "OKP".into(),
        crv: "Ed25519".into(),
        kid: KID.into(),
        x: URL_SAFE_NO_PAD.encode(signing_key().verifying_key().to_bytes()),
    }];
    config.clock = Arc::new(|| NOW);
    LicenceClient::new(config).unwrap()
}

#[test]
fn free_works_without_a_licence_and_locks_report_export() {
    let directory = tempfile::tempdir().unwrap();
    let licence = client(&directory, None);
    let view = current(&licence).unwrap();
    assert_eq!(view.plan, Plan::Free);
    assert!(require(&licence, "reports.export").is_err());
}

#[test]
fn granted_token_unlocks_report_export() {
    let directory = tempfile::tempdir().unwrap();
    let licence = client(&directory, Some(token(NOW + 86_400)));
    assert_eq!(current(&licence).unwrap().plan, Plan::Plus);
    assert!(require(&licence, "reports.export").is_ok());
}

#[test]
fn expired_token_falls_back_to_free_and_keeps_the_holder() {
    let directory = tempfile::tempdir().unwrap();
    let licence = client(&directory, Some(token(NOW - 86_400)));
    assert_eq!(current(&licence).unwrap().plan, Plan::Free);
    assert!(require(&licence, "reports.export").is_err());
    assert_eq!(licence.stored().unwrap().unwrap().holder_id, "hld_test");
}

#[test]
fn links_point_to_the_hub_pages_of_dragabyte() {
    assert_eq!(
        PlanLink::Privacy.url(),
        "https://account.pureportal.io/legal/privacy/dragabyte"
    );
}
