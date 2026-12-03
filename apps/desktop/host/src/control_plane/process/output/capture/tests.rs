#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the existing Host runtime."
)]
use super::*;

#[test]
fn diagnostic_projection_is_bounded_while_material_stays_exact() {
    if super::super::tests::isolated("diagnostic_projection_is_bounded_while_material_stays_exact")
    {
        return;
    }
    tauri::async_runtime::block_on(async {
        let bytes = vec![b'x'; MEMORY_BYTES + 1];
        let diagnostic = read_output(bytes.as_slice())
            .await
            .unwrap()
            .receive(OutputUse::Diagnostic)
            .await
            .unwrap();
        assert_eq!(&diagnostic[..MEMORY_BYTES], &bytes[..MEMORY_BYTES]);
        assert_eq!(
            &diagnostic[MEMORY_BYTES..],
            b"\n[output truncated by Sdable]\n"
        );
        let material = read_output(bytes.as_slice())
            .await
            .unwrap()
            .receive(OutputUse::Result)
            .await
            .unwrap();
        assert!(
            material == bytes,
            "diagnostic projection must not alter material"
        );
        let exact_limit = read_output(&bytes[..MEMORY_BYTES])
            .await
            .unwrap()
            .receive(OutputUse::Diagnostic)
            .await
            .unwrap();
        assert_eq!(
            exact_limit.len(),
            MEMORY_BYTES,
            "no spurious truncation marker"
        );
    });
}
