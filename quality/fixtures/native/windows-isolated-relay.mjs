// The registered relay receives neither a container ID nor an engine connection.
import { isolatedHttp } from '../../../previews/web/src/isolated-http.ts';


if (process.env.SDABLE_TEST_RESOURCE_CONTEXT || process.env.SDABLE_TEST_WSL_DISTRO || process.env.SDABLE_TEST_WSL_DOCKER_ROOT) {
  throw new Error('A relay must not inherit the Host ticket or engine configuration');
}
let id = 0;
const sockets=new Map();
const pending=new Map();
const relay=isolatedHttp(input=>new Promise((resolve,reject)=>{
  const expected=++id;
  const timer=setTimeout(()=>{
    pending.delete(expected);
    reject(new Error('Upstream timeout'));
  },16000);
  pending.set(expected,body=>{
    clearTimeout(timer);
    if (Buffer.isBuffer(body)) resolve(body);
    else reject(new Error('Upstream rejected'));
  });
  process.send({id:expected,input});
}));
relay.server.on('connection',socket=>{
  const port=socket.remotePort;
  sockets.set(port,socket);
  socket.on('close',()=>{if(sockets.get(port)===socket)sockets.delete(port);});
});
process.on('message',message=>{
  if (message?.check) {
    const socket=sockets.get(message.port);
    process.send({checked:message.check,owned:!!socket && !socket.destroyed && socket.remoteAddress==='127.0.0.1'});
    return;
  }
  const done=pending.get(message?.id);
  if (!done) return;
  pending.delete(message.id);
  done(message.body);
});
relay.server.listen(Number(process.argv[2]),'127.0.0.1',()=>process.send({port:relay.server.address().port,token:relay.token}));
process.on('disconnect',()=>relay.close());
