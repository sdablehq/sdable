import { expect, test } from "vitest";
import { permissionOptions, permissionPresentation } from "./permissionPresentation";

const options = ["allow_once", "allow_session", "allow_always", "cancel"].map(optionId => ({ optionId, name: `native ${optionId}`, kind: "allow_always" }));
const meta = { sdablePermissionOptions: [
  { optionId: "allow_always", labelZh: "始终允许", labelEn: "Always allow", role: "persistent" },
  { optionId: "allow_once", labelZh: "仅本次允许", labelEn: "Allow once", role: "default" },
  { optionId: "cancel", labelZh: "取消工具调用", labelEn: "Cancel tool call", role: "default" },
  { optionId: "allow_session", labelZh: "允许此对话", labelEn: "Allow for this conversation", role: "session" },
] };
test("Host-normalized options retain native response identities and order", () => {
  const result = permissionOptions(options, meta, true);
  expect(result.options.map(x => x.option.optionId)).toEqual(["allow_always", "allow_once", "cancel", "allow_session"]);
  expect(result.options.map(x => x.label)).toEqual(["始终允许", "仅本次允许", "取消工具调用", "允许此对话"]);
  expect(result.options[3]?.role).toBe("session");
  expect(permissionOptions(options, meta, false).options[0]?.label).toBe("Always allow");
});
test("private approval markers never imply a normalized presentation", () => {
  for (const marker of [{}, { is_mcp_tool_approval: true }]) {
    const result = permissionOptions(options, marker, true);
    expect(result.known).toBe(false);
    expect(result.options.map(x => x.label)).toEqual(options.map(x => x.name));
  }
});
test("standard ACP content and locations remain readable without private inference", () => {
  const result = permissionPresentation({ toolCallId: "1", title: "Generic", content: [{ type: "content", content: { type: "text", text: "Request" } }], locations: [{ path: "/tmp/example", line: 4 }], rawInput: { serverName: "private", description: "Private text", command: "private command" } }, { permission: { description: "Private reason" } });
  expect(result).toEqual({ source: null, body: ["Request"], sections: [["path", "/tmp/example:4"]] });
  expect(permissionPresentation({ toolCallId: "2", title: "Native title", additionalPermissions: { network: { enabled: true } } }, {})).toEqual({ source: null, body: ["Native title"], sections: [] });
});
test("Provider presentation is consumed verbatim, including normalized scope", () => {
  const projection = { source: "server", body: ["Request"], sections: [["reason", "Reason"], ["read", "/input"], ["write", "/output/**"], ["deny", "/secret"], ["network", "disabled"]] };
  expect(permissionPresentation({ toolCallId: "1", rawInput: { description: "not an authority" } }, { sdablePermissionPresentation: projection })).toBe(projection);
});
