import { serviceBundleConfiguration } from "../../lib/desktop";
import { applicationStore, type ApplicationData } from "./applicationStore";

export type BundleConfigurationAction = "templates" | "schema";
export type BundleConfigurationEnvelope = Awaited<ReturnType<typeof serviceBundleConfiguration>>;
export type BundleConfigurationRead = {
  installationBasis: string;
  value: BundleConfigurationEnvelope | null;
  error: unknown | null;
  loading: boolean;
};

const pending = new Map<string, Promise<BundleConfigurationEnvelope>>();
function key(bundleId: string, action: BundleConfigurationAction) { return JSON.stringify([bundleId, action]); }
function installationBasis(data: ApplicationData, bundleId: string): string {
  const bundle = data.bundles.items.find(item => item.id === bundleId);
  return JSON.stringify([data.bundles.revision, bundle
    ? [bundle.id, bundle.installed, bundle.installedVersion, bundle.installedPath, bundle.sourceKind]
    : null]);
}

export function selectBundleConfiguration(data: ApplicationData, bundleId: string, action: BundleConfigurationAction): BundleConfigurationRead | null {
  const entry = data.bundleConfiguration[key(bundleId, action)];
  return entry?.installationBasis === installationBasis(data, bundleId) ? entry : null;
}

export function readBundleConfiguration(bundleId: string, action: BundleConfigurationAction, refresh = false): Promise<BundleConfigurationEnvelope> {
  const data = applicationStore.getState();
  const basis = installationBasis(data, bundleId);
  const recordKey = key(bundleId, action);
  const requestKey = JSON.stringify([recordKey, basis]);
  const entry = selectBundleConfiguration(data, bundleId, action);
  if (!refresh && entry?.value && !entry.loading && !entry.error) return Promise.resolve(entry.value);
  const existing = pending.get(requestKey);
  if (existing) return existing;
  applicationStore.setState(current => ({ bundleConfiguration: {
    ...current.bundleConfiguration,
    [recordKey]: { installationBasis: basis, value: entry?.value ?? null, loading: true, error: null },
  } }));
  const request = Promise.resolve().then(async () => {
    try {
      const envelope = await serviceBundleConfiguration(bundleId, action);
      if (installationBasis(applicationStore.getState(), bundleId) !== basis) return readBundleConfiguration(bundleId, action);
      applicationStore.setState(current => ({ bundleConfiguration: {
        ...current.bundleConfiguration,
        [recordKey]: { installationBasis: basis, value: envelope, error: null, loading: false },
      } }));
      return envelope;
    } catch (error) {
      if (installationBasis(applicationStore.getState(), bundleId) !== basis) return readBundleConfiguration(bundleId, action);
      applicationStore.setState(current => ({ bundleConfiguration: {
        ...current.bundleConfiguration,
        [recordKey]: { installationBasis: basis, value: entry?.value ?? null, error, loading: false },
      } }));
      throw error;
    } finally { pending.delete(requestKey); }
  });
  pending.set(requestKey, request);
  return request;
}
