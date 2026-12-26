export type ApplicationEnvironment = "test" | "production";

export interface DeliveryConfiguration {
  readonly tilt: { readonly catalogUrl: string };
  readonly cua: { readonly catalogUrl: string };
  readonly speech: { readonly catalogUrl: string };
  readonly kata: { readonly catalogUrl: string };
  readonly preview?: { readonly catalogUrl: string };
  readonly publicKey: string;
  readonly connectTimeoutSeconds: number;
  readonly requestTimeoutSeconds: number;
}

export interface UpdaterConfiguration {
  readonly enabled: boolean;
  readonly endpoint?: string;
  readonly publicKey?: string;
  readonly requestTimeoutSeconds: number;
}

export type ConnectorCatalogTag = "test" | "stable";

export interface ConnectorsConfiguration {
  readonly catalogPackage: "@sdable/connector-catalog";
  readonly catalogTag: ConnectorCatalogTag;
  readonly checkIntervalSeconds: number;
  readonly npmRegistry: string;
}

export interface PublishingConfiguration {
  readonly tilt: { readonly artifactBaseUrl: string };
  readonly cua: { readonly artifactBaseUrl: string };
  readonly preview?: { readonly artifactBaseUrl: string };
  readonly updater: { readonly artifactBaseUrl: string };
}

export interface HostApplicationConfiguration {
  readonly schemaVersion: 1;
  readonly environment: ApplicationEnvironment;
  readonly delivery: DeliveryConfiguration;
  readonly updater: UpdaterConfiguration;
  readonly connectors: ConnectorsConfiguration;
}

export interface ApplicationConfiguration extends HostApplicationConfiguration {
  readonly publishing: PublishingConfiguration;
}

export interface TauriConfigurationOverlay {
  readonly bundle: { readonly createUpdaterArtifacts: boolean };
  readonly plugins: {
    readonly updater: {
      readonly pubkey: string;
      readonly endpoints: readonly string[];
      readonly dangerousInsecureTransportProtocol: boolean;
    };
  };
}

export interface LoadedApplicationConfiguration {
  readonly configuration: ApplicationConfiguration;
  readonly hostConfiguration: HostApplicationConfiguration;
  readonly tauriConfiguration: TauriConfigurationOverlay;
  readonly inputDigest: string;
  readonly sources: Readonly<Record<string, string>>;
}

export interface ConfigurationInputReader {
  readonly readText: (absolutePath: string) => Promise<string | undefined>;
}

export interface ApplicationConfigurationInput {
  readonly delivery: {
    readonly tilt: { readonly catalogUrl: string };
    readonly cua: { readonly catalogUrl: string };
    readonly speech: { readonly catalogUrl: string };
    readonly kata: { readonly catalogUrl: string };
    readonly preview?: { readonly catalogUrl: string };
    readonly publicKeyFile: string;
    readonly connectTimeoutSeconds: number;
    readonly requestTimeoutSeconds: number;
  };
  readonly updater: {
    readonly enabled: boolean;
    readonly endpoint?: string;
    readonly publicKeyFile?: string;
    readonly requestTimeoutSeconds: number;
  };
  readonly connectors: ConnectorsConfiguration;
  readonly publishing: PublishingConfiguration;
}
