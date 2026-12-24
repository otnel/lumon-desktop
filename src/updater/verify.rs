//! Ed25519 manifest signatures and SHA-256 artifact integrity checks.
//!
//! The update public key is embedded in the app. The matching private key is
//! only stored as a GitHub Actions secret (`UPDATE_SIGNING_KEY`) and never in
//! this repository.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use ring::digest::{Context, SHA256};
use ring::signature::{ED25519, UnparsedPublicKey};

/// Ed25519 public key (raw 32 bytes, hex) for LUMON Desktop update manifests.
const UPDATE_PUBLIC_KEY_HEX: &str =
    "fb8aefdf7b4fabe9935e73ee01cd84ce71b0321577c947a579c2f5d59eb31380";

fn decode_hex_fixed<const N: usize>(raw: &str) -> Result<[u8; N], String> {
    let value = raw.trim();
    if value.len() != N * 2 {
        return Err("La firma de actualización tiene un tamaño inválido.".to_string());
    }
    let bytes = value.as_bytes();
    let mut out = [0u8; N];
    for index in 0..N {
        let hi = hex_nibble(bytes[index * 2])?;
        let lo = hex_nibble(bytes[index * 2 + 1])?;
        out[index] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Result<u8, String> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err("La firma de actualización no es hexadecimal.".to_string()),
    }
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn verify_manifest_signature(manifest: &[u8], signature_hex: &str) -> Result<(), String> {
    let public_key = decode_hex_fixed::<32>(UPDATE_PUBLIC_KEY_HEX)
        .map_err(|_| "La clave pública de actualización no es válida.".to_string())?;
    verify_with_key(&public_key, manifest, signature_hex)
}

pub(super) fn verify_with_key(
    public_key: &[u8],
    manifest: &[u8],
    signature_hex: &str,
) -> Result<(), String> {
    let signature = decode_hex_fixed::<64>(signature_hex)?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(manifest, &signature)
        .map_err(|_| "La firma del manifiesto de actualización no es válida.".to_string())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|_| "No se pudo abrir el archivo descargado para verificarlo.".to_string())?;
    let mut context = Context::new(&SHA256);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| "No se pudo leer el archivo descargado.".to_string())?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(hex_encode(context.finish().as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    #[test]
    fn embedded_public_key_is_well_formed() {
        let key = decode_hex_fixed::<32>(UPDATE_PUBLIC_KEY_HEX).expect("valid public key");
        assert_eq!(key.len(), 32);
    }

    #[test]
    fn signature_round_trips_and_rejects_tampering() {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("generate key");
        let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("key pair");
        let public = key_pair.public_key().as_ref().to_vec();
        let manifest = b"{\"schema\":1,\"version\":\"0.2.0\"}";
        let signature = hex_encode(key_pair.sign(manifest).as_ref());
        assert!(verify_with_key(&public, manifest, &signature).is_ok());
        assert!(verify_with_key(&public, b"{\"schema\":1,\"version\":\"9.9.9\"}", &signature).is_err());
        assert!(verify_with_key(&public, manifest, "not-hex").is_err());
    }

    #[test]
    fn sha256_matches_known_vector() {
        let mut context = Context::new(&SHA256);
        context.update(b"abc");
        assert_eq!(
            hex_encode(context.finish().as_ref()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
