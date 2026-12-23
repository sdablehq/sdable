#!/usr/bin/env node
import {appendFileSync, existsSync} from 'node:fs'
import {createInterface} from 'node:readline'
import {setTimeout as delay} from 'node:timers/promises'

const file = name => new URL(name, import.meta.url)
const revision = import.meta.url.split('/').pop().split('.')[0]
const pid = process.pid
const trace = (method, detail = {}) => appendFileSync(file('wire'), JSON.stringify({pid, revision, method, ...detail}) + '\n')
const send = payload => console.log(JSON.stringify({jsonrpc: '2.0', ...payload}))
const configOptions = [{id:'model',category:'model',type:'select',currentValue:'fixture/base',options:[{value:'fixture/base',name:'Base'}]}, {id:'thought_level',category:'thought_level',type:'select',currentValue:'low',options:[{value:'low',name:'Low'}]}]
if (process.argv.includes('models')) {
  trace('models')
  console.log('fixture/base\n{}')
  process.exit(0)
}
if (process.argv.includes('--version')) {
  trace('--version')
  console.log('1.0.0')
  process.exit(0)
}
setInterval(() => {
  if (existsSync(file('disconnect-' + pid))) process.exit(0)
}, 15).unref()
for await (const line of createInterface({input: process.stdin})) {
  const {method, id, params} = JSON.parse(line)
  const sessionId = params?.sessionId ?? ('local-' + pid)
  const markers = method === 'session/prompt' ? JSON.stringify(params.prompt.filter(block => !block.annotations)).match(/LOCAL_SEND_[A-Z0-9]+/g) ?? [] : []
  const claim = params?._meta?.['sdable.com/input-claim']
  trace(method, {sessionId, markers, session:claim?.sessionId, turn:claim?.turnId, launchers: params?.mcpServers?.map(server => server.command)})
  if (method === 'initialize') {
    const held = existsSync(file('hold'))
    const until = Date.now() + 15000
    while (existsSync(file('hold'))) {
      if (Date.now() > until) throw Error('local initialize barrier expired')
      await delay(10)
    }
    if (held && existsSync(file('refuse'))) {
      send({id, error:{code:-32603,message:'local shared initialize refused ' + pid}})
    } else {
      send({id, result:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'1'},agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}}})
    }
  } else if (method === 'session/new' || method === 'session/load') {
    send({id, result:{sessionId, configOptions}})
  } else if (method === 'session/prompt') {
    send({method:'session/update', params:{sessionId, update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'local response'}}}})
    send({id, result:{stopReason:'end_turn'}})
  } else if (id !== undefined) {
    send({id, result:{configOptions}})
  }
}
