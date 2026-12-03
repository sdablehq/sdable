#!/usr/bin/env node
import { createInterface } from 'node:readline';
import { appendFileSync } from 'node:fs';
const rl = createInterface({ input: process.stdin });
let nextSession = 1;
let pendingPrompt = null;
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
rl.on('line', (line) => {
  let request;
  try { request = JSON.parse(line); } catch { return; }
  if ((request.id === 99 || request.id === 100) && request.result) {
    appendFileSync(new URL('./permission-log.json', import.meta.url), JSON.stringify(request) + '\n');
    return;
  }
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentInfo: { name: 'OpenCode', version: 'test' },
      agentCapabilities: { promptCapabilities: { image: false, audio: false, embeddedContext: false } },
      authMethods: []
    } });
    return;
  }
  if (request.method === 'session/new') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      sessionId: 'acp-' + nextSession++,
      configOptions: [{id:'mode',category:'mode',type:'select',currentValue:request.params.configId==='mode'?request.params.value:'plan',options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}, {
        id: 'model', category: 'model', type: 'select', currentValue: 'opencode/test',
        options: [{ value: 'opencode/test', name: 'OpenCode Test' }]
      }]
    } });
    return;
  }
  if (request.method === 'session/set_config_option') {
    if (request.params.type !== undefined || typeof request.params.value !== 'string') {
      send({ jsonrpc: '2.0', id: request.id, error: { code: -32602, message: 'invalid select config request shape' } });
      return;
    }
    send({ jsonrpc: '2.0', id: request.id, result: {
      configOptions: [{id:'mode',category:'mode',type:'select',currentValue:request.params.configId==='mode'?request.params.value:'plan',options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}, {
        id: 'model', category: 'model', type: 'select', currentValue: request.params.value,
        options: [{ value: 'opencode/test', name: 'OpenCode Test' }]
      }]
    } });
    return;
  }
  if (request.method === 'session/prompt') {
    pendingPrompt = request.id;
    if (String(request.params.prompt[0].text).includes('Disconnect with pending')) {
      send({ jsonrpc: '2.0', id: 99, method: 'session/request_permission', params: {
        sessionId: request.params.sessionId,
        toolCall: { toolCallId: 'tool-pending', title: 'Pending native approval' },
        options: [{ optionId: 'allow-pending', name: 'Allow', kind: 'allow_once' }]
      } });
      setTimeout(() => process.exit(0), 100);
      return;
    }
    if (String(request.params.prompt[0].text).includes('Disconnect me')) {
      send({ jsonrpc: '2.0', method: 'session/update', params: {
        sessionId: request.params.sessionId,
        update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'Visible before disconnect' } }
      } });
      setTimeout(() => process.exit(0), 25);
      return;
    }
    send({ jsonrpc: '2.0', id: 99, method: 'session/request_permission', params: {
      sessionId: request.params.sessionId,
      toolCall: { toolCallId: 'tool-1' },
      options: [
        { optionId: 'allow-once', name: 'Allow once', kind: 'allow_once' },
        { optionId: 'reject-once', name: 'Reject', kind: 'reject_once' }
      ]
    } });
    if (String(request.params.prompt[0].text).includes('with approval')) {
      send({ jsonrpc: '2.0', id: 100, method: 'session/request_permission', params: {
        sessionId: request.params.sessionId,
        toolCall: { toolCallId: 'tool-2', title: 'Additional access', rawInput: {command:'pwd'} },
        options: [
          { optionId: 'allow-turn', name: 'Allow for turn', kind: 'allow_once', _meta: {scope:'turn'} },
          { optionId: 'allow-session', name: 'Allow for session', kind: 'allow_once', _meta: {scope:'session'} },
          { optionId: 'reject-extra', name: 'Reject', kind: 'reject_once' }
        ]
      } });
    }
    const promptText = String(request.params.prompt[0].text);
    const delay = promptText.includes('Cancel me') ? 2000 : promptText.includes('with approval') ? 250 : 50;
    setTimeout(() => {
      if (pendingPrompt !== request.id) return;
      send({ jsonrpc: '2.0', method: 'session/update', params: {
        sessionId: request.params.sessionId,
        update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'Hello from ' } }
      } });
      send({ jsonrpc: '2.0', method: 'session/update', params: {
        sessionId: request.params.sessionId,
        update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'OpenCode' } }
      } });
    }, 50);
    setTimeout(() => {
      if (pendingPrompt !== request.id) return;
      send({ jsonrpc: '2.0', id: request.id, result: { stopReason: 'end_turn' } });
      pendingPrompt = null;
    }, delay);
    return;
  }
  if (request.method === 'session/cancel' && pendingPrompt !== null) {
    const id = pendingPrompt;
    pendingPrompt = null;
    send({ jsonrpc: '2.0', id, result: { stopReason: 'cancelled' } });
  }
});
