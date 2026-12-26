// Only the signer needs updater credentials. Windows environment names ignore case.
export function withoutUpdaterCredentials(environment: NodeJS.ProcessEnv = process.env): NodeJS.ProcessEnv {
  return Object.fromEntries(Object.entries(environment).filter(([key]) => !key.toUpperCase().startsWith("TAURI_SIGNING_")));
}
