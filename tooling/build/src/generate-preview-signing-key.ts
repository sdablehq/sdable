import { generateKeyPairSync } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";

mkdirSync(".runtime", { recursive: true });
const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const privatePath = ".runtime/preview-signing-private.pem";
const publicPath = ".runtime/preview-signing-public-key.txt";
writeFileSync(privatePath, privateKey.export({ type: "pkcs8", format: "pem" }), { mode: 0o600 });
const publicDer = publicKey.export({ type: "spki", format: "der" });
writeFileSync(publicPath, `${publicDer.subarray(publicDer.length - 32).toString("base64")}\n`);
process.stdout.write(`Generated Preview signing material at ${privatePath} and ${publicPath}.\n`);
