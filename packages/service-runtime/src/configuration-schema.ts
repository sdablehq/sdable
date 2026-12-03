const DRAFT_07 = 'http://json-schema.org/draft-07/schema#';

interface UiRule {
  effect: 'SHOW';
  condition: { scope: string; schema: { const: string }; failWhenUndefined: boolean };
}
interface UiElement { type: string; [key: string]: unknown }

const control = (scope: string, key: string, controlHint?: string, rule?: UiRule): UiElement => ({
  type: 'Control', scope, i18n: `service.${key}`,
  ...(controlHint ? { options: { controlHint } } : {}),
  ...(rule ? { rule } : {}),
});
const group = (key: string, elements: UiElement[], rule?: UiRule): UiElement => ({
  type: 'Group', i18n: `service.${key}`, elements,
  ...(rule ? { rule } : {}),
});
const show = (scope: string, value: string): UiRule => ({
  effect: 'SHOW',
  condition: { scope, schema: { const: value }, failWhenUndefined: true },
});

export function configurationSchema(bundleId: string) {
  if (bundleId !== 'web' && bundleId !== 'tauri') throw new Error(`Unknown Service Bundle ${bundleId}`);
  const tauri = bundleId === 'tauri';
  const schema = {
    $schema: DRAFT_07,
    type: 'object',
    title: 'Service Bundle configuration',
    description: 'Bundle-owned configuration for one independently started Service.',
    required: ['kind', 'execution', 'workingDirectory', 'start', 'environment', 'timeoutSeconds'],
    properties: {
      kind: { type: 'string', title: 'Service type', description: 'backend is an API, protocol, task or data service; web is a browser-facing app; tauri is a native desktop app.', enum: tauri ? ['tauri'] : ['backend', 'web'] },
      execution: {
        title: 'Execution environment',
        type: 'object', required: ['kind'],
        properties: {
          kind: { type: 'string', title: 'Execution kind', description: 'hostProcess uses the local shell; appleContainer uses the declared image and workspace mount.', enum: tauri ? ['hostProcess'] : ['hostProcess', 'appleContainer'] },
          ...(!tauri ? {
            imageReference: { type: 'string', title: 'Image reference', description: 'Container image reference used for an appleContainer Service.' },
            workspaceTarget: { type: 'string', title: 'Workspace mount target', description: 'Absolute path where the workspace is mounted inside the container.' },
          } : {}),
        },
        ...(!tauri ? { if: { properties: { kind: { const: 'appleContainer' } }, required: ['kind'] }, then: { required: ['imageReference', 'workspaceTarget'], properties: { imageReference: { pattern: '\\S' }, workspaceTarget: { pattern: '^/' } } } } : {}),
      },
      workingDirectory: { type: 'string', title: 'Working directory', description: 'Workspace-relative directory. Use . for the workspace root; parent traversal and absolute paths are rejected.', pattern: '\\S' },
      setup: { type: ['string', 'null'], title: 'Setup command', description: 'Optional shell command run before Start in the same execution context.' },
      start: { type: 'string', title: 'Start command', description: 'Shell command that starts the Service after Setup.', pattern: '\\S' },
      environment: { type: 'string', title: 'Environment variables', description: 'One KEY=VALUE per line, with optional comments and quoted values. References may use ${services.SERVICE_ID.url}, .host or .port for declared dependencies.' },
      timeoutSeconds: { type: 'integer', title: 'Startup timeout', description: 'Maximum startup duration in seconds, from 5 to 600.', minimum: 5, maximum: 600 },
      ...(!tauri ? {
        port: { type: 'integer', title: 'Service port', description: 'Port exposed by a web or backend Service, from 1 to 65535.', minimum: 1, maximum: 65535 },
        readiness: {
          title: 'Readiness check',
          type: 'object', required: ['kind'],
          properties: {
            kind: { type: 'string', title: 'Readiness kind', description: 'Use HTTP route or TCP port to determine when the Service is ready.', enum: ['http', 'tcp'] },
            path: { type: 'string', title: 'HTTP check path', description: 'Absolute HTTP route beginning with one slash, such as /health.' },
          },
          if: { properties: { kind: { const: 'http' } }, required: ['kind'] },
          then: { required: ['path'], properties: { path: { pattern: '^/(?!/)' } } },
        },
      } : {}),
    },
  };
  if (!tauri) schema.required.push('port', 'readiness');
  return schema;
}

function configurationUiSchema(bundleId: string): UiElement {
  const tauri = bundleId === 'tauri';
  const identity = [control('#/properties/workingDirectory', 'workingDirectory', 'workspacePath')];
  const runtime = [
    ...(!tauri ? [
      group('container', [
        control('#/properties/execution/properties/imageReference', 'imageReference'),
        control('#/properties/execution/properties/workspaceTarget', 'workspaceTarget', 'workspacePath'),
      ], show('#/properties/execution/properties/kind', 'appleContainer')),
      { type: 'HorizontalLayout', elements: [
        control('#/properties/port', 'port'),
        control('#/properties/readiness/properties/kind', 'readinessKind'),
      ] },
      control('#/properties/readiness/properties/path', 'readinessPath', undefined, show('#/properties/readiness/properties/kind', 'http')),
    ] : []),
    control('#/properties/timeoutSeconds', 'timeoutSeconds'),
  ];
  return { type: 'VerticalLayout', elements: [
    group('identity', identity),
    group('startup', [
      control('#/properties/setup', 'setup', 'command'),
      control('#/properties/start', 'start', 'command'),
      control('#/properties/environment', 'environment', 'environment'),
    ]),
    group('runtime', runtime),
  ] };
}

const messages: Record<string, Record<string, string>> = {
  'zh-CN': {
    identity: '服务身份', workingDirectory: '工作目录',
    startup: '启动命令', setup: '准备命令', start: '启动命令', environment: '环境变量',
    runtime: '运行与就绪', container: '容器',
    imageReference: '镜像引用', workspaceTarget: '工作区挂载位置',
    port: '服务端口', readinessKind: '就绪检查', readinessPath: 'HTTP 检查路径',
    timeoutSeconds: '启动超时（秒）',
  },
  'en-US': {
    identity: 'Service identity', workingDirectory: 'Working directory',
    startup: 'Startup commands', setup: 'Setup command', start: 'Start command', environment: 'Environment variables',
    runtime: 'Runtime and readiness', container: 'Container',
    imageReference: 'Image reference', workspaceTarget: 'Workspace mount target',
    port: 'Service port', readinessKind: 'Readiness check', readinessPath: 'HTTP check path',
    timeoutSeconds: 'Startup timeout (seconds)',
  },
};

const hints: Record<string, Record<string, string>> = {
  'zh-CN': {
    workingDirectory: '相对于 workspace/，使用 . 表示根目录。',
    setup: '可选；先于启动命令，在同一执行环境中运行。',
    start: '启动此服务的命令。',
    environment: '每行 KEY=VALUE；可引用已声明的依赖服务。',
    imageReference: '运行容器所用的镜像。',
    workspaceTarget: '工作区在容器内的绝对路径。',
    port: '服务监听端口，1–65535。',
    readinessKind: '使用 HTTP 路径或 TCP 端口判断就绪。',
    readinessPath: '以 / 开头的单斜杠路由，例如 /health。',
    timeoutSeconds: '等待启动就绪的秒数，5–600。',
  },
  'en-US': {
    workingDirectory: 'Relative to workspace/; use . for its root.',
    setup: 'Optional; runs before Start in the same execution context.',
    start: 'Command that starts this Service.',
    environment: 'One KEY=VALUE per line; declared Service references are allowed.',
    imageReference: 'Image used to run the container.',
    workspaceTarget: 'Absolute container path for the workspace.',
    port: 'Listening port, 1–65535.',
    readinessKind: 'Check an HTTP route or TCP port for readiness.',
    readinessPath: 'Route beginning with one slash, such as /health.',
    timeoutSeconds: 'Seconds to wait for startup readiness, 5–600.',
  },
};

const translations = Object.fromEntries(Object.entries(messages).map(([locale, labels]) => [
  locale, {
    ...Object.fromEntries(Object.entries(labels).flatMap(([key, value]) => [
      [`service.${key}`, value], [`service.${key}.label`, value],
    ])),
    ...Object.fromEntries(Object.entries(hints[locale] ?? {}).map(([key, value]) => [`service.${key}.description`, value])),
  },
]));

export function configurationDescriptor(bundleId: string) {
  return {
    schemaVersion: 1,
    schema: configurationSchema(bundleId),
    uiSchema: configurationUiSchema(bundleId),
    translations,
  };
}
