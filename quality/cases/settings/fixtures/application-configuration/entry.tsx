import { render } from "vitest-browser-react/pure";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {ApplicationConfiguration} from "@desktop/types/applicationConfiguration";
import { ApplicationConfigurationDetails } from "@desktop/features/settings/ApplicationConfigurationDetails";
declare const window: Window & {calls:string[];releaseConfiguration:(value:ApplicationConfiguration)=>void};
export function mountFixture(container: HTMLElement, search: string) {

const params = new URLSearchParams(search);
const environment:ApplicationConfiguration["environment"] = params.get("environment") === "production" ? "production" : "test";
const local = environment === "test";
const base = local ? "http://127.0.0.1:43180/" : "https://delivery.example.invalid/";
window.calls = [];
mockIPC(async command => {
        window.calls.push(command);
        if (command !== "get_application_configuration") throw Error("Unexpected effect: " + command);
        if (params.has("hold")) return new Promise(resolve => { window.releaseConfiguration = resolve; });
        if (params.has("failure")) throw { code: 90520, message: "Configuration unavailable", data: { errorId: "fixture-configuration-unavailable", sources: [{ message: "Host projection unavailable" }] } };
        const configuration:ApplicationConfiguration = {
          environment,
          tiltCatalogUrl: local ? "file:///local-delivery/tilt/catalog.json" : base + "tilt/catalog.json",
          previewEnabled: local,
          previewCatalogUrl: local ? "file:///local-delivery/preview/catalog.json" : null,
          updater: { enabled: !local, endpoint: local ? null : base + "app/latest.json", disabledReason: local ? "disabled" : null },
          connectors: { catalogPackage: "@sdable/connector-catalog", catalogTag: "stable", checkIntervalSeconds: 21600, npmRegistry: local ? "http://127.0.0.1:4873/" : "https://registry.npmjs.org/" },
        };return configuration;
      }, { shouldMockEvents: true });
return render(<ApplicationConfigurationDetails locale={params.get("locale") === "en-US" ? "en-US" : "zh-CN"} />, { container });
}
