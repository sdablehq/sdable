export const ACTION_MODULES = ["session", "change", "preview", "behavior"] as const;

export type ActionModuleDomain = (typeof ACTION_MODULES)[number];
