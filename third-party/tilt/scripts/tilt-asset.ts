import { componentSigningPayload, type ComponentAsset } from "@sdable/build-tools/component-asset";

export type TiltAsset = ComponentAsset;
export const tiltAssetSigningPayload = (asset: Omit<TiltAsset, "signature">) => componentSigningPayload("tilt", asset);
