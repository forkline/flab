//! Hashes and keys for extensions, from `ring`, which `flab` has for TLS already. It is written to
//! take the same time for every secret. MD5 is from RustCrypto: it protects nothing, and services
//! still ask for it.
//!
//! All of it calculates, and nothing else: the only call to the system is for random numbers, which
//! the lock allows.

use std::num::NonZeroU32;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use md5::{Digest as _, Md5};
use ring::rand::SystemRandom;
use ring::signature::{self, EcdsaKeyPair, Ed25519KeyPair, KeyPair as _, RsaKeyPair};
use ring::{aead, digest, hmac, pbkdf2};
use rquickjs::{Ctx, Exception, Function, Object, Result};

/// The longest key that PBKDF2 makes, in bytes.
const LONGEST_KEY: usize = 4096;
/// The most work of one PBKDF2: rounds times the blocks of the key. It's native code, which the
/// engine can't stop. This takes a few seconds.
const MOST_ROUNDS: u64 = 10_000_000;

fn bytes(ctx: &Ctx, packed: &str) -> Result<Vec<u8>> {
    BASE64
        .decode(packed)
        .map_err(|_| Exception::throw_type(ctx, "These aren’t bytes."))
}

fn wrong<T>(ctx: &Ctx, message: &str) -> Result<T> {
    Err(Exception::throw_message(ctx, message))
}

fn hash(ctx: &Ctx, name: &str) -> Result<&'static digest::Algorithm> {
    Ok(match name {
        "sha1" => &digest::SHA1_FOR_LEGACY_USE_ONLY,
        "sha256" => &digest::SHA256,
        "sha384" => &digest::SHA384,
        "sha512" => &digest::SHA512,
        _ => return wrong(ctx, &format!("Flab doesn’t have the hash `{name}`.")),
    })
}

fn mac(ctx: &Ctx, name: &str) -> Result<hmac::Algorithm> {
    Ok(match name {
        "sha1" => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        "sha256" => hmac::HMAC_SHA256,
        "sha384" => hmac::HMAC_SHA384,
        "sha512" => hmac::HMAC_SHA512,
        _ => return wrong(ctx, &format!("Flab doesn’t have HMAC with `{name}`.")),
    })
}

fn do_digest(ctx: Ctx, name: String, data: String) -> Result<String> {
    let data = bytes(&ctx, &data)?;
    if name == "md5" {
        return Ok(BASE64.encode(Md5::digest(data)));
    }
    Ok(BASE64.encode(digest::digest(hash(&ctx, &name)?, &data)))
}

fn do_hmac(ctx: Ctx, name: String, key: String, data: String) -> Result<String> {
    let key = hmac::Key::new(mac(&ctx, &name)?, &bytes(&ctx, &key)?);
    Ok(BASE64.encode(hmac::sign(&key, &bytes(&ctx, &data)?)))
}

fn do_pbkdf2(
    ctx: Ctx,
    name: String,
    password: String,
    salt: String,
    iterations: u32,
    length: usize,
) -> Result<String> {
    let algorithm = match name.as_str() {
        "sha1" => pbkdf2::PBKDF2_HMAC_SHA1,
        "sha256" => pbkdf2::PBKDF2_HMAC_SHA256,
        "sha384" => pbkdf2::PBKDF2_HMAC_SHA384,
        "sha512" => pbkdf2::PBKDF2_HMAC_SHA512,
        _ => return wrong(&ctx, &format!("Flab doesn’t have PBKDF2 with `{name}`.")),
    };
    let Some(iterations) = NonZeroU32::new(iterations) else {
        return wrong(&ctx, "PBKDF2 needs at least one iteration.");
    };
    if length > LONGEST_KEY {
        return wrong(&ctx, "Flab makes keys of at most 4096 bytes with PBKDF2.");
    }
    if length == 0 {
        return wrong(&ctx, "PBKDF2 needs a length of at least one byte.");
    }
    let block = match name.as_str() {
        "sha1" => 20,
        "sha256" => 32,
        "sha384" => 48,
        _ => 64,
    };
    if u64::from(iterations.get()) * length.div_ceil(block) as u64 > MOST_ROUNDS {
        return wrong(
            &ctx,
            "Flab does at most 10 million rounds of PBKDF2, counted once for each block of the key.",
        );
    }
    let mut key = vec![0; length];
    let (password, salt) = (bytes(&ctx, &password)?, bytes(&ctx, &salt)?);
    pbkdf2::derive(algorithm, iterations, &salt, &password, &mut key);
    Ok(BASE64.encode(key))
}

/// AES-GCM with a tag of 16 bytes at the end. `None` if it can't be opened.
fn do_aead(
    ctx: Ctx,
    seal: bool,
    key: String,
    iv: String,
    extra: String,
    data: String,
) -> Result<Option<String>> {
    let key = bytes(&ctx, &key)?;
    let algorithm = match key.len() {
        16 => &aead::AES_128_GCM,
        32 => &aead::AES_256_GCM,
        _ => return wrong(&ctx, "Flab has AES-GCM with keys of 128 and 256 bits."),
    };
    let Ok(key) = aead::UnboundKey::new(algorithm, &key) else {
        return wrong(&ctx, "This key can’t be used.");
    };
    let key = aead::LessSafeKey::new(key);
    let Ok(iv) = aead::Nonce::try_assume_unique_for_key(&bytes(&ctx, &iv)?) else {
        return wrong(&ctx, "Flab has AES-GCM with an `iv` of 12 bytes.");
    };
    let extra = aead::Aad::from(bytes(&ctx, &extra)?);
    let mut data = bytes(&ctx, &data)?;
    if seal {
        return match key.seal_in_place_append_tag(iv, extra, &mut data) {
            Ok(()) => Ok(Some(BASE64.encode(data))),
            Err(_) => wrong(&ctx, "This is too long to encrypt."),
        };
    }
    let opened = key.open_in_place(iv, extra, &mut data);
    Ok(opened.ok().map(|plain| BASE64.encode(plain)))
}

fn rsa_key(ctx: &Ctx, der: &[u8]) -> Result<RsaKeyPair> {
    let key = RsaKeyPair::from_pkcs8(der).or_else(|_| RsaKeyPair::from_der(der));
    key.or_else(|why| {
        wrong(
            ctx,
            &format!("Flab can’t sign with this RSA key: it needs 2048 to 4096 bits ({why})."),
        )
    })
}

/// With `point`, `key` is only the number of the private key.
fn ec_key(
    ctx: &Ctx,
    algorithm: &'static signature::EcdsaSigningAlgorithm,
    key: &[u8],
    point: &[u8],
) -> Result<EcdsaKeyPair> {
    let random = SystemRandom::new();
    let pair = if point.is_empty() {
        EcdsaKeyPair::from_pkcs8(algorithm, key, &random)
    } else {
        EcdsaKeyPair::from_private_key_and_public_key(algorithm, key, point, &random)
    };
    pair.or_else(|why| {
        wrong(
            ctx,
            &format!("Flab can’t use this EC key, or its curve doesn’t fit the hash ({why})."),
        )
    })
}

fn ed_key(ctx: &Ctx, key: &[u8]) -> Result<Ed25519KeyPair> {
    let pair = if key.len() == 32 {
        Ed25519KeyPair::from_seed_unchecked(key)
    } else {
        Ed25519KeyPair::from_pkcs8_maybe_unchecked(key)
    };
    pair.or_else(|why| wrong(ctx, &format!("Flab can’t use this Ed25519 key ({why}).")))
}

fn ecdsa(ctx: &Ctx, scheme: &str) -> Result<&'static signature::EcdsaSigningAlgorithm> {
    Ok(match scheme {
        "ecdsa-p256-sha256-fixed" => &signature::ECDSA_P256_SHA256_FIXED_SIGNING,
        "ecdsa-p256-sha256-der" => &signature::ECDSA_P256_SHA256_ASN1_SIGNING,
        "ecdsa-p384-sha384-fixed" => &signature::ECDSA_P384_SHA384_FIXED_SIGNING,
        "ecdsa-p384-sha384-der" => &signature::ECDSA_P384_SHA384_ASN1_SIGNING,
        _ => return no_scheme(ctx, scheme),
    })
}

fn no_scheme<T>(ctx: &Ctx, scheme: &str) -> Result<T> {
    wrong(ctx, &format!("Flab can’t sign or check with `{scheme}`."))
}

fn do_sign(ctx: Ctx, scheme: String, key: String, point: String, data: String) -> Result<String> {
    let (key, data) = (bytes(&ctx, &key)?, bytes(&ctx, &data)?);
    let random = SystemRandom::new();
    let rsa: Option<&dyn signature::RsaEncoding> = match scheme.as_str() {
        "rsa-pkcs1-sha256" => Some(&signature::RSA_PKCS1_SHA256),
        "rsa-pkcs1-sha384" => Some(&signature::RSA_PKCS1_SHA384),
        "rsa-pkcs1-sha512" => Some(&signature::RSA_PKCS1_SHA512),
        "rsa-pss-sha256" => Some(&signature::RSA_PSS_SHA256),
        "rsa-pss-sha384" => Some(&signature::RSA_PSS_SHA384),
        "rsa-pss-sha512" => Some(&signature::RSA_PSS_SHA512),
        _ => None,
    };
    if let Some(padding) = rsa {
        let key = rsa_key(&ctx, &key)?;
        let mut signed = vec![0; key.public().modulus_len()];
        return match key.sign(padding, &random, &data, &mut signed) {
            Ok(()) => Ok(BASE64.encode(signed)),
            Err(_) => wrong(&ctx, "It couldn’t be signed."),
        };
    }
    if scheme == "ed25519" {
        return Ok(BASE64.encode(ed_key(&ctx, &key)?.sign(&data)));
    }
    let algorithm = ecdsa(&ctx, &scheme)?;
    let key = ec_key(&ctx, algorithm, &key, &bytes(&ctx, &point)?)?;
    match key.sign(&random, &data) {
        Ok(signed) => Ok(BASE64.encode(signed)),
        Err(_) => wrong(&ctx, "It couldn’t be signed."),
    }
}

fn do_verify(
    ctx: Ctx,
    scheme: String,
    public: String,
    signed: String,
    data: String,
) -> Result<bool> {
    use signature::VerificationAlgorithm;
    let algorithm: &'static dyn VerificationAlgorithm = match scheme.as_str() {
        "rsa-pkcs1-sha1" => &signature::RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY,
        "rsa-pkcs1-sha256" => &signature::RSA_PKCS1_2048_8192_SHA256,
        "rsa-pkcs1-sha384" => &signature::RSA_PKCS1_2048_8192_SHA384,
        "rsa-pkcs1-sha512" => &signature::RSA_PKCS1_2048_8192_SHA512,
        "rsa-pss-sha256" => &signature::RSA_PSS_2048_8192_SHA256,
        "rsa-pss-sha384" => &signature::RSA_PSS_2048_8192_SHA384,
        "rsa-pss-sha512" => &signature::RSA_PSS_2048_8192_SHA512,
        "ecdsa-p256-sha256-fixed" => &signature::ECDSA_P256_SHA256_FIXED,
        "ecdsa-p256-sha256-der" => &signature::ECDSA_P256_SHA256_ASN1,
        "ecdsa-p384-sha384-fixed" => &signature::ECDSA_P384_SHA384_FIXED,
        "ecdsa-p384-sha384-der" => &signature::ECDSA_P384_SHA384_ASN1,
        "ed25519" => &signature::ED25519,
        _ => return no_scheme(&ctx, &scheme),
    };
    let key = signature::UnparsedPublicKey::new(algorithm, bytes(&ctx, &public)?);
    let checked = key.verify(&bytes(&ctx, &data)?, &bytes(&ctx, &signed)?);
    Ok(checked.is_ok())
}

/// A new private key, as PKCS#8.
fn do_generate(ctx: Ctx, kind: String) -> Result<String> {
    let random = SystemRandom::new();
    let made = match kind.as_str() {
        "p256" => {
            let algorithm = &signature::ECDSA_P256_SHA256_FIXED_SIGNING;
            EcdsaKeyPair::generate_pkcs8(algorithm, &random)
        }
        "p384" => {
            let algorithm = &signature::ECDSA_P384_SHA384_FIXED_SIGNING;
            EcdsaKeyPair::generate_pkcs8(algorithm, &random)
        }
        "ed25519" => Ed25519KeyPair::generate_pkcs8(&random),
        _ => return wrong(&ctx, &format!("Flab can’t make `{kind}` keys.")),
    };
    made.map_or_else(
        |_| wrong(&ctx, "There are no random numbers."),
        |made| Ok(BASE64.encode(made)),
    )
}

/// The public key of a private one: `RSAPublicKey` for RSA, else the point or the 32 bytes.
fn do_public(ctx: Ctx, kind: String, key: String, point: String) -> Result<String> {
    let key = bytes(&ctx, &key)?;
    Ok(match kind.as_str() {
        "rsa" => BASE64.encode(rsa_key(&ctx, &key)?.public().as_ref()),
        "ed25519" => BASE64.encode(ed_key(&ctx, &key)?.public_key()),
        "p256" | "p384" => {
            let algorithm = if kind == "p256" {
                &signature::ECDSA_P256_SHA256_FIXED_SIGNING
            } else {
                &signature::ECDSA_P384_SHA384_FIXED_SIGNING
            };
            let key = ec_key(&ctx, algorithm, &key, &bytes(&ctx, &point)?)?;
            BASE64.encode(key.public_key())
        }
        _ => return wrong(&ctx, &format!("Flab doesn’t know `{kind}` keys.")),
    })
}

/// What Flab's `crypto` module is made of.
pub fn own<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>> {
    let own = Object::new(ctx.clone())?;
    own.set("digest", Function::new(ctx.clone(), do_digest)?)?;
    own.set("hmac", Function::new(ctx.clone(), do_hmac)?)?;
    own.set("pbkdf2", Function::new(ctx.clone(), do_pbkdf2)?)?;
    own.set("aead", Function::new(ctx.clone(), do_aead)?)?;
    own.set("sign", Function::new(ctx.clone(), do_sign)?)?;
    own.set("verify", Function::new(ctx.clone(), do_verify)?)?;
    own.set("generate", Function::new(ctx.clone(), do_generate)?)?;
    own.set("publicKey", Function::new(ctx.clone(), do_public)?)?;
    Ok(own)
}
