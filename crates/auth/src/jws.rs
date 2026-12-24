// SPDX-License-Identifier: AGPL-3.0-or-later
//! Signed JSON Web Tokens with ES256 (ECDSA on P-256 with SHA-256), for
//! the ID tokens Rosela issues as an OpenID Connect provider, and the
//! matching JSON Web Key.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{
    ECDSA_P256_SHA256_FIXED, ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair,
    UnparsedPublicKey,
};
use serde_json::{Value, json};

#[derive(Debug, thiserror::Error)]
pub enum JwsError {
    #[error("signing key could not be made or read")]
    Key,
    #[error("token is malformed or its signature does not match")]
    Invalid,
}

/// A new private key as PKCS#8 DER.
pub fn generate_key() -> Result<Vec<u8>, JwsError> {
    let rng = SystemRandom::new();
    EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
        .map(|d| d.as_ref().to_vec())
        .map_err(|_| JwsError::Key)
}

pub struct Signer {
    kid: String,
    pair: EcdsaKeyPair,
}

impl Signer {
    pub fn from_pkcs8(kid: &str, pkcs8: &[u8]) -> Result<Self, JwsError> {
        let rng = SystemRandom::new();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8, &rng)
            .map_err(|_| JwsError::Key)?;
        Ok(Self {
            kid: kid.to_owned(),
            pair,
        })
    }

    /// The uncompressed public point (65 bytes).
    pub fn public_key(&self) -> Vec<u8> {
        self.pair.public_key().as_ref().to_vec()
    }

    /// Signs the claims as a compact JWS.
    pub fn sign(&self, claims: &Value) -> Result<String, JwsError> {
        let header = json!({ "alg": "ES256", "typ": "JWT", "kid": self.kid });
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let rng = SystemRandom::new();
        let sig = self
            .pair
            .sign(&rng, input.as_bytes())
            .map_err(|_| JwsError::Key)?;
        Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref())))
    }
}

/// The public JSON Web Key of an uncompressed P-256 point.
pub fn jwk(kid: &str, public_key: &[u8]) -> Option<Value> {
    if public_key.len() != 65 || public_key[0] != 4 {
        return None;
    }
    Some(json!({
        "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": kid,
        "x": URL_SAFE_NO_PAD.encode(&public_key[1..33]),
        "y": URL_SAFE_NO_PAD.encode(&public_key[33..65]),
    }))
}

/// Checks a compact JWS against an uncompressed P-256 point and returns
/// its claims.
pub fn verify(token: &str, public_key: &[u8]) -> Result<Value, JwsError> {
    let mut parts = token.split('.');
    let (Some(h), Some(c), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(JwsError::Invalid);
    };
    let header: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(h).map_err(|_| JwsError::Invalid)?)
            .map_err(|_| JwsError::Invalid)?;
    if header["alg"] != "ES256" {
        return Err(JwsError::Invalid);
    }
    let sig = URL_SAFE_NO_PAD.decode(s).map_err(|_| JwsError::Invalid)?;
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public_key)
        .verify(format!("{h}.{c}").as_bytes(), &sig)
        .map_err(|_| JwsError::Invalid)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(c).map_err(|_| JwsError::Invalid)?)
        .map_err(|_| JwsError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify() {
        let key = generate_key().unwrap_or_default();
        let signer = Signer::from_pkcs8("k1", &key);
        assert!(signer.is_ok());
        let Ok(signer) = signer else { return };
        let token = signer.sign(&json!({ "sub": "abc" })).unwrap_or_default();
        let public = signer.public_key();
        assert_eq!(verify(&token, &public).ok(), Some(json!({ "sub": "abc" })));
        let mut forged = token.clone();
        forged.push('x');
        assert!(verify(&forged, &public).is_err());
        let other = Signer::from_pkcs8("k2", &generate_key().unwrap_or_default());
        assert!(other.is_ok_and(|o| verify(&token, &o.public_key()).is_err()));
        let jwk = jwk("k1", &public).unwrap_or_default();
        assert_eq!(jwk["crv"], "P-256");
        assert_eq!(jwk["kid"], "k1");
    }
}
