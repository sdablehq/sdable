//! Build-time verification using the same verifier and formats as the desktop updater.
use base64::{Engine, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};
use std::{
    env, fs,
    io::{self, Read},
    process::ExitCode,
};

fn verify(bytes: &[u8], key: &str, signature: &str) -> Result<(), Box<dyn std::error::Error>> {
    let key = PublicKey::decode(&String::from_utf8(STANDARD.decode(key.trim())?)?)?;
    let signature = Signature::decode(&String::from_utf8(STANDARD.decode(signature.trim())?)?)?;
    key.verify(bytes, &signature, true)?;
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args_os().nth(1).ok_or("Missing update artifact")?;
    let version = env::args().nth(2).ok_or("Missing update version")?;
    let mut input = String::new();
    io::stdin().take(16384).read_to_string(&mut input)?;
    let (key, signature) = input.split_once('\n').ok_or("Missing signature")?;
    verify(&fs::read(path)?, key, signature)?;
    update_verifier::verify_version(signature.trim(), &version)?;
    Ok(())
}

fn main() -> ExitCode {
    if run().is_ok() {
        return ExitCode::SUCCESS;
    }
    eprintln!("Updater artifact signature verification failed");
    ExitCode::FAILURE
}
