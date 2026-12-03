import { GlobeIcon } from "../../components/ui/icons";

export function PreviewBundleIcon({ id, label }: { id: string; label: string }) {
  return id === "tauri"
    ? <img className="preview-bundle-icon" src={new URL("../../../resources/third-party/tauri-brand/TAURI_Glyph_Color.svg", import.meta.url).href} alt={label} />
    : <GlobeIcon className="preview-bundle-icon" size={42} role="img" aria-label={label} />;
}
