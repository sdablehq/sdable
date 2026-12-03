const plans: Record<string, string> = { fast: "快速验证（fast）", full: "完整验证（full）" };
const layers: Record<string, string> = {
  "static-contract": "静态合约",
  unit: "单元测试",
  protocol: "协议测试",
  runtime: "运行时测试",
  build: "构建检查",
  browser: "浏览器测试",
  native: "原生环境测试",
  "provider-live": "真实 Provider 测试",
};
const policies: Record<string, string> = {
  "catalog-integrity": "测试目录与计划一致性",
  "command-admission": "命令准入合约",
  "core-authority": "Core 权威边界",
  "error-localization": "错误诊断与本地化",
  "host-execution-boundaries": "Host 执行边界",
  "native-api-parity": "原生接口一致性",
  "openspec-compatibility": "OpenSpec 兼容性",
  "product-copy": "产品文案规范",
  "product-presentation": "产品呈现",
  "provider-contract": "Provider 协议合约",
  "release-artifact": "发布产物",
  "source-maintainability": "源码可维护性",
  "visual-contract": "视觉合约",
};
const capabilities: Record<string, string> = {
  "agent-tool-access": "Agent 工具与范围访问",
  "agent-activity-presentation": "Agent 活动呈现",
  "agent-conversation-presentation": "Agent 会话呈现",
  "agent-input-presentation": "Agent 输入呈现",
  "service-configuration": "Service 配置",
  "managed-component-delivery": "受管组件交付",
  "scenario-guide-management": "场景 Guide 管理",
  "agent-conversation": "Agent 会话",
  "behavior-catalog": "规范与原则目录",
  "change-definition": "变更定义",
  "managed-execution": "受治理执行",
  "managed-workspace": "受治理工作区",
  "preview-runtime": "预览运行时",
  "project-management": "项目管理",
  "ready-acceptance": "Ready 与验收",
  "release-verification": "发布验证",
  "trusted-evidence-candidate-gate": "可信证据与 Candidate 门禁",
};

export const planLabel = (id: string) => plans[id] ?? id;
export const layerLabel = (id: string) => layers[id] ?? id;
export const policyLabel = (id: string) => policies[id] ? `${policies[id]}（${id}）` : id;
export const capabilityLabel = (id: string) => capabilities[id] ? `${capabilities[id]}（${id}）` : id;
