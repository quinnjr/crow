/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! CRX3 packages, as the Chrome Web Store serves them, and extension ids.
//!
//! A CRX3 file is the magic `Cr24`, the version 3 and a header length as
//! little-endian `u32`s, a protocol buffer header, then a ZIP archive.
//! <https://chromium.googlesource.com/chromium/src/+/main/components/crx_file/crx3.proto>
//!
//! The header holds the signed data, which names the extension's id, and
//! proofs: RSA (PKCS #1 v1.5) or ECDSA P-256 public keys with SHA-256
//! signatures over the signed data and the archive. A package is accepted
//! only if every proof is valid and one is by the key the id is derived from.
//! Packages from the Chrome Web Store also carry a proof by the store's
//! publisher key; [`Crx::signed_by_web_store`] says whether it is there.

use std::fmt;

use ecdsa::signature::hazmat::PrehashVerifier;
use p256::NistP256;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::pkcs8::spki::DecodePublicKey;
use rsa::signature::Verifier;
use sha2::{Digest, Sha256};
use url::Url;

const MAGIC: &[u8; 4] = b"Cr24";
const SIGNATURE_CONTEXT: &[u8] = b"CRX3 SignedData\x00";
/// The most proofs a package may carry. Each is checked over the whole
/// archive, so a package must not be able to ask for many checks. Store
/// packages carry three.
const MAX_PROOFS: usize = 8;
/// The Chrome version sent to the Web Store. It refuses packages whose
/// `minimum_chrome_version` is newer than this.
pub const CHROME_VERSION: &str = "143.0.0.0";
/// The SHA-256 hash of the Chrome Web Store's publisher key, an ECDSA P-256
/// key. Every package the store serves carries a proof by it.
const WEB_STORE_PUBLISHER_KEY_HASH: [u8; 32] = [
    0x61, 0xf7, 0xf2, 0xa6, 0xbf, 0xcf, 0x74, 0xcd, 0x0b, 0xc1, 0xfe, 0x24, 0x97, 0xcc, 0x9b, 0x04,
    0x25, 0x4c, 0x65, 0x8f, 0x79, 0xf2, 0x14, 0x53, 0x92, 0x86, 0x7e, 0xa8, 0x36, 0x63, 0x67, 0xcf,
];

#[derive(Debug, Eq, PartialEq)]
pub enum CrxError {
    NotCrx,
    UnsupportedVersion(u32),
    Truncated,
    MalformedHeader,
    /// No proof is by the key the package's id is derived from.
    NoDeveloperProof,
    BadSignature,
    WrongId {
        expected: String,
        found: String,
    },
}

impl fmt::Display for CrxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CrxError::NotCrx => f.write_str("not a CRX package"),
            CrxError::UnsupportedVersion(version) => {
                write!(f, "CRX version {version} is not supported")
            },
            CrxError::Truncated => f.write_str("the package is truncated"),
            CrxError::MalformedHeader => f.write_str("the package header is malformed"),
            CrxError::NoDeveloperProof => {
                f.write_str("the package is not signed by the key its id comes from")
            },
            CrxError::BadSignature => f.write_str("a package signature is invalid"),
            CrxError::WrongId { expected, found } => {
                write!(f, "expected extension {expected}, got {found}")
            },
        }
    }
}

impl std::error::Error for CrxError {}

/// A verified CRX3 package.
#[derive(Debug)]
pub struct Crx<'a> {
    /// The extension's id: 32 letters from `a` to `p`.
    pub id: String,
    /// The ZIP archive of the extension's files.
    pub archive: &'a [u8],
    /// Whether the Chrome Web Store's publisher key signed the package.
    pub signed_by_web_store: bool,
}

/// Whether `id` is an extension id: 32 letters from `a` to `p`.
pub fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

/// The extension id for a key or a hash: the first 16 bytes, each half byte
/// written as a letter from `a` to `p`.
fn id_from_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(16)
        .flat_map(|byte| [byte >> 4, byte & 0xF])
        .map(|nibble| char::from(b'a' + nibble))
        .collect()
}

/// The extension id derived from a DER-encoded public key.
pub fn extension_id_for_key(public_key: &[u8]) -> String {
    id_from_bytes(&Sha256::digest(public_key))
}

/// The extension id in `input`: a bare id, or a Chrome Web Store page such as
/// `https://chromewebstore.google.com/detail/name/<id>`.
pub fn parse_chrome_web_store_id(input: &str) -> Option<String> {
    let input = input.trim();
    if is_extension_id(input) {
        return Some(input.to_owned());
    }
    let url = Url::parse(input).ok()?;
    if !matches!(
        url.host_str()?,
        "chromewebstore.google.com" | "chrome.google.com"
    ) {
        return None;
    }
    url.path_segments()?
        .rfind(|segment| is_extension_id(segment))
        .map(str::to_owned)
}

/// Where the Chrome Web Store serves the package for extension `id`.
pub fn chrome_web_store_download_url(id: &str) -> Url {
    let mut url = Url::parse("https://clients2.google.com/service/update2/crx")
        .expect("the store URL is valid");
    url.query_pairs_mut()
        .append_pair("response", "redirect")
        .append_pair("prodversion", CHROME_VERSION)
        .append_pair("acceptformat", "crx3")
        .append_pair("x", &format!("id={id}&uc"));
    url
}

/// One field of a protocol buffer message: its number and, for a
/// length-delimited field, its bytes.
fn length_delimited_fields(mut message: &[u8]) -> Result<Vec<(u64, &[u8])>, CrxError> {
    fn varint(bytes: &mut &[u8]) -> Result<u64, CrxError> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = bytes.split_first().ok_or(CrxError::MalformedHeader)?;
            *bytes = rest;
            value |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(CrxError::MalformedHeader)
    }
    fn skip<'a>(bytes: &mut &'a [u8], length: usize) -> Result<&'a [u8], CrxError> {
        if bytes.len() < length {
            return Err(CrxError::MalformedHeader);
        }
        let (taken, rest) = bytes.split_at(length);
        *bytes = rest;
        Ok(taken)
    }

    let mut fields = Vec::new();
    while !message.is_empty() {
        let key = varint(&mut message)?;
        match key & 7 {
            0 => {
                varint(&mut message)?;
            },
            1 => {
                skip(&mut message, 8)?;
            },
            2 => {
                let length = usize::try_from(varint(&mut message)?)
                    .map_err(|_| CrxError::MalformedHeader)?;
                // The messages Satellite reads have a handful of fields; a
                // header of many empty ones is not a real package.
                if fields.len() >= MAX_FIELDS {
                    return Err(CrxError::MalformedHeader);
                }
                fields.push((key >> 3, skip(&mut message, length)?));
            },
            5 => {
                skip(&mut message, 4)?;
            },
            _ => return Err(CrxError::MalformedHeader),
        }
    }
    Ok(fields)
}

/// The most length-delimited fields a header message may have.
const MAX_FIELDS: usize = 64;

/// Field numbers in `CrxFileHeader`, `AsymmetricKeyProof` and `SignedData`.
const HEADER_SHA256_WITH_RSA: u64 = 2;
const HEADER_SHA256_WITH_ECDSA: u64 = 3;
const HEADER_SIGNED_HEADER_DATA: u64 = 10000;
const PROOF_PUBLIC_KEY: u64 = 1;
const PROOF_SIGNATURE: u64 = 2;
const SIGNED_DATA_CRX_ID: u64 = 1;

struct Proof<'a> {
    public_key: &'a [u8],
    signature: &'a [u8],
}

fn proof(message: &[u8]) -> Result<Proof<'_>, CrxError> {
    let mut public_key = None;
    let mut signature = None;
    for (field, value) in length_delimited_fields(message)? {
        match field {
            PROOF_PUBLIC_KEY => public_key = Some(value),
            PROOF_SIGNATURE => signature = Some(value),
            _ => {},
        }
    }
    Ok(Proof {
        public_key: public_key.ok_or(CrxError::MalformedHeader)?,
        signature: signature.ok_or(CrxError::MalformedHeader)?,
    })
}

fn verify_rsa(proof: &Proof, message: &[u8]) -> Result<(), CrxError> {
    let key = rsa::PublicKey::from_public_key_der(proof.public_key)
        .map_err(|_| CrxError::BadSignature)?;
    let signature = Signature::try_from(proof.signature).map_err(|_| CrxError::BadSignature)?;
    VerifyingKey::<Sha256>::new(key)
        .verify(message, &signature)
        .map_err(|_| CrxError::BadSignature)
}

/// An ECDSA signature in DER, `SEQUENCE { INTEGER r, INTEGER s }`, as the 64
/// bytes `r || s`.
fn ecdsa_signature_from_der(der: &[u8]) -> Option<[u8; 64]> {
    let (&tag, rest) = der.split_first()?;
    let (&length, mut rest) = rest.split_first()?;
    if tag != 0x30 || usize::from(length) != rest.len() {
        return None;
    }
    let mut raw = [0u8; 64];
    for half in raw.as_chunks_mut::<32>().0 {
        let (&tag, after) = rest.split_first()?;
        let (&length, after) = after.split_first()?;
        let length = usize::from(length);
        if tag != 0x02 || length > after.len() {
            return None;
        }
        let (integer, after) = after.split_at(length);
        let integer = match integer {
            [0, rest @ ..] => rest,
            _ => integer,
        };
        if integer.len() > 32 {
            return None;
        }
        half[32 - integer.len()..].copy_from_slice(integer);
        rest = after;
    }
    rest.is_empty().then_some(raw)
}

fn verify_ecdsa(proof: &Proof, message: &[u8]) -> Result<(), CrxError> {
    let key = <elliptic_curve::PublicKey<NistP256> as elliptic_curve::pkcs8::DecodePublicKey>::from_public_key_der(proof.public_key)
        .map_err(|_| CrxError::BadSignature)?;
    let raw = ecdsa_signature_from_der(proof.signature).ok_or(CrxError::BadSignature)?;
    let signature =
        ecdsa::Signature::<NistP256>::from_slice(&raw).map_err(|_| CrxError::BadSignature)?;
    ecdsa::VerifyingKey::<NistP256>::from(&key)
        .verify_prehash(&Sha256::digest(message), &signature)
        .map_err(|_| CrxError::BadSignature)
}

impl<'a> Crx<'a> {
    /// Parses and verifies a CRX3 package. If `expected_id` is given, the
    /// package must be that extension.
    pub fn parse(bytes: &'a [u8], expected_id: Option<&str>) -> Result<Crx<'a>, CrxError> {
        if bytes.len() < 12 || &bytes[..4] != MAGIC {
            return Err(CrxError::NotCrx);
        }
        let word = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let version = word(4);
        if version != 3 {
            return Err(CrxError::UnsupportedVersion(version));
        }
        let header_length = word(8) as usize;
        let header_end = 12usize
            .checked_add(header_length)
            .filter(|&end| end <= bytes.len())
            .ok_or(CrxError::Truncated)?;
        let header = &bytes[12..header_end];
        let archive = &bytes[header_end..];

        let mut rsa_proofs = Vec::new();
        let mut ecdsa_proofs = Vec::new();
        let mut signed_header_data = None;
        for (field, value) in length_delimited_fields(header)? {
            match field {
                HEADER_SHA256_WITH_RSA => rsa_proofs.push(proof(value)?),
                HEADER_SHA256_WITH_ECDSA => ecdsa_proofs.push(proof(value)?),
                HEADER_SIGNED_HEADER_DATA => signed_header_data = Some(value),
                _ => {},
            }
        }
        if rsa_proofs.len() + ecdsa_proofs.len() > MAX_PROOFS {
            return Err(CrxError::MalformedHeader);
        }
        let signed_header_data = signed_header_data.ok_or(CrxError::MalformedHeader)?;
        let crx_id = length_delimited_fields(signed_header_data)?
            .into_iter()
            .find(|(field, _)| *field == SIGNED_DATA_CRX_ID)
            .map(|(_, value)| value)
            .filter(|value| value.len() == 16)
            .ok_or(CrxError::MalformedHeader)?;
        let id = id_from_bytes(crx_id);

        if let Some(expected) = expected_id &&
            expected != id
        {
            return Err(CrxError::WrongId {
                expected: expected.to_owned(),
                found: id,
            });
        }

        let mut message = Vec::with_capacity(
            SIGNATURE_CONTEXT.len() + 4 + signed_header_data.len() + archive.len(),
        );
        message.extend_from_slice(SIGNATURE_CONTEXT);
        message.extend_from_slice(&(signed_header_data.len() as u32).to_le_bytes());
        message.extend_from_slice(signed_header_data);
        message.extend_from_slice(archive);

        let is_developer_key = |proof: &&Proof| extension_id_for_key(proof.public_key) == id;
        if !rsa_proofs
            .iter()
            .chain(&ecdsa_proofs)
            .any(|proof| is_developer_key(&proof))
        {
            return Err(CrxError::NoDeveloperProof);
        }
        for proof in &rsa_proofs {
            verify_rsa(proof, &message)?;
        }
        for proof in &ecdsa_proofs {
            verify_ecdsa(proof, &message)?;
        }
        let signed_by_web_store = rsa_proofs
            .iter()
            .chain(&ecdsa_proofs)
            .any(|proof| Sha256::digest(proof.public_key)[..] == WEB_STORE_PUBLISHER_KEY_HASH);
        Ok(Crx {
            id,
            archive,
            signed_by_web_store,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_of_many_empty_fields_are_refused() {
        // Field 1, length 0, repeated.
        let few = [0x0A, 0x00].repeat(MAX_FIELDS);
        assert_eq!(length_delimited_fields(&few).unwrap().len(), MAX_FIELDS);
        let many = [0x0A, 0x00].repeat(MAX_FIELDS + 1);
        assert!(matches!(
            length_delimited_fields(&many),
            Err(CrxError::MalformedHeader)
        ));
    }

    #[test]
    fn ids() {
        assert!(is_extension_id("ddkjiahejlhfcafbddmgiahcphecmpfh"));
        assert!(!is_extension_id("ddkjiahejlhfcafbddmgiahcphecmpfz"));
        assert!(!is_extension_id("short"));
        assert_eq!(id_from_bytes(&[0x01, 0xEF]), "abop");
    }

    #[test]
    fn store_ids_from_urls() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        assert_eq!(parse_chrome_web_store_id(id).as_deref(), Some(id));
        assert_eq!(
            parse_chrome_web_store_id(&format!(
                "https://chromewebstore.google.com/detail/ublock-origin-lite/{id}?hl=en"
            ))
            .as_deref(),
            Some(id)
        );
        assert_eq!(
            parse_chrome_web_store_id(&format!("https://chrome.google.com/webstore/detail/x/{id}"))
                .as_deref(),
            Some(id)
        );
        assert_eq!(
            parse_chrome_web_store_id(&format!("https://evil.example/detail/x/{id}")),
            None
        );
        assert_eq!(parse_chrome_web_store_id("not an id"), None);
    }

    #[test]
    fn download_url() {
        let url = chrome_web_store_download_url("ddkjiahejlhfcafbddmgiahcphecmpfh");
        assert_eq!(url.host_str(), Some("clients2.google.com"));
        assert!(
            url.as_str()
                .contains("x=id%3Dddkjiahejlhfcafbddmgiahcphecmpfh%26uc")
        );
    }

    #[test]
    fn ecdsa_der_signatures() {
        // r = 0x01 with a sign-padding zero, s = 0x02.
        let raw = ecdsa_signature_from_der(&[0x30, 7, 0x02, 2, 0x00, 0x01, 0x02, 1, 0x02]).unwrap();
        assert_eq!(raw[31], 1);
        assert_eq!(raw[63], 2);
        assert!(ecdsa_signature_from_der(&[0x30, 3, 0x02, 1, 0x01]).is_none());
        assert!(ecdsa_signature_from_der(&[0x31, 0]).is_none());
    }

    #[test]
    fn rejects_non_crx() {
        assert_eq!(
            Crx::parse(b"PK\x03\x04", None).unwrap_err(),
            CrxError::NotCrx
        );
        let mut crx2 = b"Cr24".to_vec();
        crx2.extend_from_slice(&2u32.to_le_bytes());
        crx2.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            Crx::parse(&crx2, None).unwrap_err(),
            CrxError::UnsupportedVersion(2)
        );
        let mut truncated = b"Cr24".to_vec();
        truncated.extend_from_slice(&3u32.to_le_bytes());
        truncated.extend_from_slice(&100u32.to_le_bytes());
        assert_eq!(
            Crx::parse(&truncated, None).unwrap_err(),
            CrxError::Truncated
        );
    }
}
