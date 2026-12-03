export interface ApplicationConfiguration {
  environment: "test" | "production";
  tiltCatalogUrl: string;
  previewEnabled: boolean;
  previewCatalogUrl: string | null;
  updater: { enabled: boolean; endpoint: string | null; disabledReason: string | null };
  connectors: {
    catalogPackage: string;
    catalogTag: string;
    checkIntervalSeconds: number;
    npmRegistry: string;
  };
}
