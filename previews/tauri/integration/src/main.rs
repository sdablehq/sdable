use std::io::{Read, Write};
fn main() {
    let result = (|| -> Result<(), String> {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .map_err(|e| e.to_string())?;
        let request = serde_json::from_str(&input).map_err(|e| e.to_string())?;
        let options =
            sdable_tauri_preview_integration::project::ProjectOptions::from_environment()?;
        let response = match std::env::args().nth(1).as_deref() {
            None => serde_json::to_vec(&sdable_tauri_preview_integration::inspect(
                request, &options,
            )?),
            Some("resolve") => serde_json::to_vec(
                &sdable_tauri_preview_integration::project::resolve(&request, &options)?,
            ),
            Some(_) => return Err("unsupported integration operation".into()),
        }
        .map_err(|e| e.to_string())?;
        std::io::stdout()
            .write_all(&response)
            .map_err(|e| e.to_string())
    })();
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
