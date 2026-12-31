# 05 隔离回放的完整输入

[实测结果与取舍](sdk-evidence.md)列出覆盖范围。以下调用方只供本次对照，不进入产品或日常测试计划。检查会断言观察到的差异，升级候选后若断言变化，应核对回放结果并重新判断。

从仓库根目录运行下列命令。首次执行根据清单解析传递依赖。已有缓存时可以在两条 Cargo 命令中都加上 `--offline`。每次创建新目录，不会覆盖上次证据。

```sh
set -eu
source_doc=openspec/changes/verify-agent-driver-contract/sdk-replay.md
mkdir -p .test-results/agent-six
trial=$(mktemp -d .test-results/agent-six/sdk.XXXXXXXX)
mkdir "$trial/src"
awk '/^```toml$/{copying=1;next} /^```$/{copying=0} copying' "$source_doc" > "$trial/Cargo.toml"
awk '/^```rust$/{copying=1;next} /^```$/{copying=0} copying' "$source_doc" > "$trial/src/main.rs"
awk '/^```js$/{copying=1;next} /^```$/{copying=0} copying' "$source_doc" > "$trial/hooks.mjs"
cargo test --manifest-path "$trial/Cargo.toml" --target-dir "$trial/target"
cargo run --locked --manifest-path "$trial/Cargo.toml" --target-dir "$trial/target"
node "$trial/hooks.mjs" "$trial/target/debug/sdable-acp-replay"
```

## 独立清单

```toml
[workspace]

[package]
name = "sdable-acp-replay"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
agent-transport = { path = "../../../crates/agent-transport" }
agent-client-protocol = { version = "=5.10.0", default-features = false }
futures = "=0.3.34"
serde_json = "=1.0.157"
tokio = { version = "=1.55.1", features = ["macros", "rt", "time", "sync"] }

[[test]]
name = "rpc"
path = "../../../crates/agent-transport/tests/rpc.rs"

[[test]]
name = "transport"
path = "../../../crates/agent-transport/tests/transport.rs"
```

## 反向请求录制与迟到响应校验

使用实际 Bridge 的通知窗口生成请求。让第一个窗口结束，第二次查询自然超时，再保持第三次查询等待。两端依次收到三帧原文，核对两份回复相同后只向原窗口投递一次。试验中的查询结果为固定字符串，未访问真实通知来源。

```js
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { NotificationHooks } from '../../../apps/desktop/sidecars/acp/notifications.ts'

const requests = []
const hooks = new NotificationHooks(m => requests.push(m))
const begin = () => hooks.begin("s", { "sdable.com/notifications": { version: 1, token: "fixture" } })
const post = () => hooks.output({ session_id: "s", hook_event_name: "PostToolUse" })
const end = begin()
const cancelled = post()
end()
assert.deepEqual(await cancelled, {})
begin()
assert.deepEqual(await post(), {})
const active = post()
assert.equal(requests.length, 3)
const runs = execFileSync(process.argv[2], ["hooks"], {
  input: JSON.stringify(requests), encoding: "utf8", timeout: 10000
}).trim().split("\n").map(line => JSON.parse(line))
assert.equal(runs.length, 2)
assert.deepEqual(runs[0], runs[1])
for (const [i,frame] of runs[0].entries()) {
  assert.equal(requests[i].id, frame.id)
  assert.equal(frame.result.instructions, "ok")
  if (i < 2) {
    assert.equal(hooks.resolve(frame), true)
    assert.deepEqual(await post(), {})
  } else assert.equal(hooks.resolve(frame), true)
}
assert.equal((await active).hookSpecificOutput.additionalContext, "ok")
console.log("identical replies x3; cancelled + expired ignored; active delivered")
```

## Rust 调用方与协议记录

`Peer` 向两个调用方送入相同记录并检查线上的 JSON。握手和事件取自仓库测试与 Bridge 消息结构。请求号使用各客户端本次发出的编号，反向请求用原始编号。时间为合成值的 `NOTICE` 只检查传输保真，真正的超时由上面的 Bridge 校验。

```rust
use agent_client_protocol::{Client, Lines, UntypedMessage, v1::schema as v1};
use agent_transport::{
    Routes, acp, json_lines,
    rpc::{JsonRpcEnvelope, json_rpc_envelope, write_rpc},
};
use futures::{SinkExt, StreamExt, TryStreamExt, channel::mpsc};
use serde_json::{Value as V, json};
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, atomic::AtomicBool, mpsc as sync},
    time::Duration,
};

const NOTICE: &str = r#"{"jsonrpc":"2.0","method":"_sdable/notifications","id":"sdable-notice:fixture","params":{"sessionId":"s","token":"fixture","expiresAt":1500}}"#;
fn hello() -> V {
    json!({"protocolVersion":1,"agentCapabilities":{"loadSession":true,"sessionCapabilities":{"resume":{}}}})
}
fn legacy() -> V {
    json!({"protocolVersion":1,"agentCapabilities":{"sessionCapabilities":{"resume":{},"close":false},"promptCapabilities":{"image":true}},"authMethods":[{"methodId":"shell","type":"terminal"}]})
}
fn update(kind: &str, text: &str) -> V {
    let mut u = json!({"sessionUpdate":kind,"messageId":"m","content":{"type":"text","text":text}});
    if kind == "sdable_item_status" {
        u = json!({"sessionUpdate":kind,"messageId":"m","_meta":{"sdable.com/item-status":"completed","sdable":{"itemCompletion":{"version":1,"scope":"message"}}}})
    }
    json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":u}})
}
fn args(m: &str) -> V {
    match m {
        "initialize" => {
            json!({"protocolVersion":1,"clientCapabilities":{"fs":{"readTextFile":false,"writeTextFile":false},"terminal":false,"auth":{"terminal":false}},"clientInfo":{"name":"fixture","version":"1"}})
        }
        "session/new" => json!({"cwd":"/isolated","mcpServers":[]}),
        "session/load" | "session/resume" => {
            json!({"sessionId":"s","cwd":"/isolated","mcpServers":[]})
        }
        "session/prompt" => {
            json!({"sessionId":"s","prompt":[{"type":"text","text":"fixture"}],"_meta":{"sdable.com/notifications":{"version":1,"token":"fixture"}}})
        }
        _ => unreachable!(),
    }
}
fn trace(log: &Log, value: V) {
    log.lock().unwrap().push(value)
}
type Log = Arc<Mutex<Vec<V>>>;
type Input = mpsc::UnboundedReceiver<io::Result<String>>;
type Output = mpsc::UnboundedSender<String>;
struct Peer {
    tx: mpsc::UnboundedSender<io::Result<String>>,
    rx: mpsc::UnboundedReceiver<String>,
    log: Log,
}
impl Peer {
    fn send(&self, v: V) {
        self.tx.unbounded_send(Ok(v.to_string())).unwrap()
    }
    fn result(&self, id: &V, result: V) {
        self.send(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
    async fn next(&mut self) -> V {
        serde_json::from_str(&self.rx.next().await.expect("wire closed")).unwrap()
    }
    async fn take(&mut self, m: &str) -> V {
        let v = self.next().await;
        assert_eq!(v["method"], m, "{v}");
        if v["params"] != args(m) {
            assert_eq!(m, "session/resume");
            println!("params {m} {}", v["params"]);
            assert_eq!(v["params"], json!({"sessionId":"s","cwd":"/isolated"}))
        }
        v["id"].clone()
    }
    async fn start(&mut self) {
        let i = self.take("initialize").await;
        self.result(&i, hello());
        let n = self.take("session/new").await;
        self.result(&n, json!({"sessionId":"s"}))
    }
}
fn local_write(out: &Output, v: V) {
    let mut writer = vec![];
    write_rpc(&mut writer, &v).unwrap();
    out.unbounded_send(String::from_utf8(writer).unwrap())
        .unwrap()
}
async fn current(mut input: Input, out: Output, log: Log, disconnect: bool) {
    let (events, updates) = sync::channel();
    let routes = Routes {
        pending: &Mutex::new(BTreeMap::new()),
        sessions: &Mutex::new(BTreeMap::from([("s".into(), events)])),
        alive: &AtomicBool::new(true),
    };
    let mut id = 0;
    let mut send = |m: &str| {
        id += 1;
        let waiting = routes.register(id).unwrap();
        let v = if m == "initialize" {
            acp::initialize(
                id,
                args(m)["clientInfo"].clone(),
                args(m)["clientCapabilities"].clone(),
            )
        } else {
            json!({"jsonrpc":"2.0","id":id,"method":m,"params":args(m)})
        };
        local_write(&out, v);
        (id, waiting)
    };
    for m in [
        "initialize",
        "session/new",
        "session/prompt",
        "session/prompt",
        "session/load",
        "session/resume",
    ] {
        let (request, rx) = send(m);
        let extra = (disconnect && m == "session/prompt").then(|| send("session/new").1);
        loop {
            let Some(Ok(line)) = input.next().await else {
                routes.disconnect(&json!("closed"), &V::Null);
                for wait in [Some(rx), extra].into_iter().flatten() {
                    trace(&log, wait.try_recv().unwrap())
                }
                return;
            };
            let Some(Ok(v)) = json_lines(line.as_bytes()).next() else {
                continue;
            };
            match json_rpc_envelope(&v) {
                JsonRpcEnvelope::Response { id, .. } => {
                    if let Some(tx) = id.as_i64().and_then(|n| routes.take_response(&n)) {
                        tx.send(v).unwrap()
                    }
                }
                JsonRpcEnvelope::Request { .. } | JsonRpcEnvelope::Notification { .. } => {
                    let Some(tx) = routes.session(v["params"]["sessionId"].as_str().unwrap())
                    else {
                        continue;
                    };
                    tx.send(v).unwrap();
                    let event = updates.try_recv().unwrap();
                    trace(&log, event["params"].clone());
                    if let Some(id) = event.get("id") {
                        local_write(
                            &out,
                            json!({"jsonrpc":"2.0","id":id,"result":{"instructions":"ok"}}),
                        )
                    }
                    if event.pointer("/params/update/content/text") == Some(&json!("cancel")) {
                        for c in acp::cancel_prompt(request, "s") {
                            local_write(&out, c)
                        }
                    }
                }
                _ => {}
            }
            if let Ok(v) = rx.try_recv() {
                let r = &v["result"];
                if m == "initialize" && acp::verify_version(r).is_err() {
                    trace(&log, json!("rejected"));
                    return;
                }
                trace(&log, r.clone());
                break;
            }
        }
    }
}
async fn sdk(input: Input, out: Output, log: Log, disconnect: bool) {
    let lines = Lines::new(out.sink_map_err(io::Error::other), input);
    let on_req = log.clone();
    let on_update = log.clone();
    let (cancel_tx, mut cancel_rx) = mpsc::unbounded::<()>();
    let r = Client
        .v1()
        .on_receive_request(
            async move |q: UntypedMessage, res, _| {
                assert_eq!(q.method(), "_sdable/notifications");
                assert_eq!(q.params["sessionId"], "s");
                trace(&on_req, q.params);
                res.respond(json!({"instructions":"ok"}))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |n: UntypedMessage, _| {
                assert_eq!(n.method(), "session/update");
                if n.params.pointer("/update/content/text") == Some(&json!("cancel")) {
                    cancel_tx.unbounded_send(()).unwrap()
                }
                trace(&on_update, n.params);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_with(lines, async move |cx| {
            macro_rules! send {
                ($ty:ty,$m:literal) => {
                    cx.send_request(serde_json::from_value::<$ty>(args($m)).unwrap())
                };
            }
            let init = send!(v1::InitializeRequest, "initialize")
                .block_task()
                .await?;
            trace(&log, json!(init));
            if json!(init)["protocolVersion"] != 1 {
                return Ok(());
            }
            let new = send!(v1::NewSessionRequest, "session/new")
                .block_task()
                .await?;
            trace(&log, json!(new));
            if !disconnect {
                trace(
                    &log,
                    json!(
                        send!(v1::PromptRequest, "session/prompt")
                            .block_task()
                            .await?
                    ),
                );
            }
            let p = send!(v1::PromptRequest, "session/prompt");
            if disconnect {
                let other = send!(v1::NewSessionRequest, "session/new");
                let (a, b) = futures::join!(p.block_task(), other.block_task());
                for e in [a.unwrap_err(), b.unwrap_err()] {
                    assert!(
                        agent_client_protocol::is_incoming_transport_closed(&e),
                        "{e}"
                    );
                    trace(&log, json!("closed"))
                }
                return Ok(());
            }
            cancel_rx.next().await.unwrap();
            p.cancel()?;
            cx.send_notification(v1::CancelNotification::new("s"))?;
            trace(&log, json!(p.block_task().await?));
            trace(
                &log,
                json!(
                    send!(v1::LoadSessionRequest, "session/load")
                        .block_task()
                        .await?
                ),
            );
            trace(
                &log,
                json!(
                    send!(v1::ResumeSessionRequest, "session/resume")
                        .block_task()
                        .await?
                ),
            );
            Ok(())
        })
        .await;
    if let Err(e) = r {
        if disconnect {
            panic!("{e}")
        }
        if !agent_client_protocol::is_incoming_transport_closed(&e) {
            println!("SDK error: {e}")
        }
    }
}
fn pair(use_sdk: bool, disconnect: bool) -> (Peer, impl Future<Output = ()>) {
    let (tx, input) = mpsc::unbounded();
    let (out, rx) = mpsc::unbounded();
    let log = Log::default();
    let p = Peer {
        tx,
        rx,
        log: log.clone(),
    };
    (p, async move {
        if use_sdk {
            sdk(input, out, log, disconnect).await
        } else {
            current(input, out, log, disconnect).await
        }
    })
}
async fn dialogue(candidate: bool) {
    let (mut p, run) = pair(candidate, false);
    let log = p.log.clone();
    let peer = async move {
        p.start().await;
        let first = p.take("session/prompt").await;
        p.send(update("agent_message_chunk", "first"));
        p.result(&first, json!({"stopReason":"end_turn"}));
        let id = p.take("session/prompt").await;
        let notice: V = serde_json::from_str(NOTICE).unwrap();
        let mut collision = notice.clone();
        collision["id"] = id.clone();
        p.send(collision);
        let v = p.next().await;
        assert_eq!(v["id"], id);
        assert_eq!(v["result"]["instructions"], "ok");
        p.send(notice.clone());
        assert_eq!(
            p.next().await,
            json!({"jsonrpc":"2.0","id":notice["id"],"result":{"instructions":"ok"}})
        );
        p.send(update("agent_message_chunk", "one"));
        p.send(update("sdable_item_status", ""));
        p.send(update("agent_message_chunk", "cancel"));
        let c = p.next().await;
        assert_eq!(c["method"], "$/cancel_request");
        assert_eq!(c["params"]["requestId"], id);
        let c = p.next().await;
        assert_eq!(c["method"], "session/cancel");
        assert_eq!(c["params"]["sessionId"], "s");
        p.result(&id, json!({"stopReason":"cancelled"}));
        let load = p.take("session/load").await;
        p.result(&id, json!({"stopReason":"end_turn"}));
        p.send(update("agent_message_chunk", "history"));
        p.result(&load, json!({}));
        let resume = p.take("session/resume").await;
        p.result(&resume, json!({}));
        assert!(p.rx.next().await.is_none());
    };
    futures::join!(run, peer);
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 13, "{log:?}");
    assert_eq!(log[0]["protocolVersion"], 1);
    assert_eq!(log[0]["agentCapabilities"]["loadSession"], true);
    assert_eq!(
        log[0]["agentCapabilities"]["sessionCapabilities"]["resume"],
        json!({})
    );
    assert_eq!(log[1]["sessionId"], "s");
    assert_eq!(log[2], update("agent_message_chunk", "first")["params"]);
    assert_eq!(log[3]["stopReason"], "end_turn");
    for i in [4, 5] {
        assert_eq!(log[i], serde_json::from_str::<V>(NOTICE).unwrap()["params"])
    }
    for (i, text) in [(6, "one"), (8, "cancel"), (10, "history")] {
        assert_eq!(log[i], update("agent_message_chunk", text)["params"])
    }
    assert_eq!(log[7], update("sdable_item_status", "")["params"]);
    assert_eq!(log[9]["stopReason"], "cancelled");
    assert_eq!(log[11], json!({}));
    assert_eq!(log[12], json!({}));
    println!(
        "lifecycle: new(s) first end_turn reverse x2 one item-status cancel cancelled load(history) resume"
    )
}
async fn closed(candidate: bool) {
    let (mut old, run1) = pair(candidate, true);
    let (mut new, run2) = pair(candidate, true);
    let l1 = old.log.clone();
    let l2 = new.log.clone();
    let peer = async move {
        old.start().await;
        new.start().await;
        let a = old.take("session/prompt").await;
        let b = new.take("session/prompt").await;
        for q in [&mut old, &mut new] {
            q.take("session/new").await;
            q.send(serde_json::from_str(NOTICE).unwrap());
            assert_eq!(q.next().await["id"], "sdable-notice:fixture")
        }
        assert_eq!(a == b, !candidate);
        if a != b {
            old.result(&b, json!({"stopReason":"end_turn"}))
        }
        drop(old.tx);
        while old.rx.next().await.is_some() {}
        assert_eq!(new.log.lock().unwrap().len(), 3);
        new.send(serde_json::from_str(NOTICE).unwrap());
        assert_eq!(new.next().await["id"], "sdable-notice:fixture");
        drop(new.tx);
    };
    futures::join!(run1, run2, peer);
    for l in [l1, l2] {
        assert!(
            l.lock()
                .unwrap()
                .ends_with(&[json!("closed"), json!("closed")])
        )
    }
    println!("two connections: same reverse ID; old EOF, new responsive; 2+2 waiters closed")
}
async fn init(candidate: bool, value: V) -> V {
    let (mut p, run) = pair(candidate, false);
    let log = p.log.clone();
    let peer = async move {
        let i = p.take("initialize").await;
        p.result(&i, value);
        if let Some(v) = p.rx.next().await {
            assert_eq!(
                serde_json::from_str::<V>(&v).unwrap()["method"],
                "session/new"
            );
            return true;
        }
        false
    };
    let (_, sent) = futures::join!(run, peer);
    let v = log
        .lock()
        .unwrap()
        .first()
        .cloned()
        .unwrap_or(json!("rejected"));
    println!("init: {v} business={sent}");
    assert_eq!(sent, v["protocolVersion"] == 1);
    v
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("hooks") {
        let requests: Vec<V> = serde_json::from_reader(io::stdin()).unwrap();
        for candidate in [false, true] {
            let (mut p, run) = pair(candidate, true);
            let peer = async {
                p.start().await;
                p.take("session/prompt").await;
                p.take("session/new").await;
                let mut replies = vec![];
                for q in &requests {
                    p.send(q.clone());
                    let r = p.next().await;
                    assert_eq!(r["id"], q["id"]);
                    assert_eq!(p.log.lock().unwrap().last().unwrap(), &q["params"]);
                    replies.push(r)
                }
                println!("{}", json!(replies));
                drop(p.tx);
            };
            tokio::time::timeout(Duration::from_secs(5), async { futures::join!(run, peer) })
                .await
                .unwrap();
        }
        return;
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        restore().await;
        flush().await
    })
    .await
    .unwrap();
    for candidate in [false, true] {
        println!("{}", if candidate { "SDK" } else { "current" });
        tokio::time::timeout(Duration::from_secs(5), async {
            dialogue(candidate).await;
            closed(candidate).await;
            for bad in [json!({"protocolVersion":2}), json!({})] {
                init(candidate, bad).await;
            }
            let result = init(candidate, legacy()).await;
            assert_eq!(
                acp::AcpAuthMethod::from_initialize(&result)
                    .iter()
                    .any(|x| x.requires_terminal()),
                !candidate
            );
            println!(
                "terminal={} restore={:?}",
                acp::AcpAuthMethod::from_initialize(&result)
                    .iter()
                    .any(|x| x.requires_terminal()),
                acp::AcpNegotiatedCapabilities::from_initialize(&result).restore
            );
        })
        .await
        .unwrap()
    }
    let item = update("sdable_item_status", "");
    println!(
        "typed update: {}",
        serde_json::from_value::<v1::SessionNotification>(item["params"].clone()).unwrap_err()
    );
}
#[derive(Default)]
struct Broken;
impl io::Write for Broken {
    fn write(&mut self, v: &[u8]) -> io::Result<usize> {
        Ok(v.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
}
impl futures::io::AsyncWrite for Broken {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        v: &[u8],
    ) -> std::task::Poll<io::Result<usize>> {
        std::task::Poll::Ready(io::Write::write(&mut *self, v))
    }
    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        std::task::Poll::Ready(io::Write::flush(&mut *self))
    }
    fn poll_close(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}
async fn flush() {
    let v = acp::cancel_prompt(1, "s")[1].clone();
    let e = write_rpc(&mut Broken, &v).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
    println!("current write: {:?}", e.kind());
    for typed in [true, false] {
        let reader = futures::stream::pending::<io::Result<Vec<u8>>>().into_async_read();
        let connection = Client
            .v1()
            .connect_with(
                agent_client_protocol::ByteStreams::new(Broken, reader),
                async |cx| {
                    let result = if typed {
                        cx.send_notification(v1::CancelNotification::new("s"))
                    } else {
                        cx.send_notification(UntypedMessage::new(
                            "session/cancel",
                            json!({"sessionId":"s"}),
                        )?)
                    };
                    assert!(result.is_ok());
                    println!("SDK typed={typed} send_notification: {result:?}");
                    result?;
                    std::future::pending::<Result<(), agent_client_protocol::Error>>().await
                },
            )
            .await;
        let error = connection.unwrap_err();
        assert_eq!(error.code, agent_client_protocol::ErrorCode::INTERNAL_ERROR);
        println!("SDK connection: {error:?}")
    }
}
async fn restore() {
    let wrong = json!({"sessionId":"other"});
    for mode in ["current", "typed", "raw"] {
        let (t, input) = mpsc::unbounded();
        let (out, mut rx) = mpsc::unbounded::<String>();
        let peer = async {
            for m in ["initialize", "session/load", "session/resume"] {
                let message: V = serde_json::from_str(&rx.next().await.unwrap()).unwrap();
                assert_eq!(message["method"], m);
                let result = if m == "initialize" {
                    hello()
                } else {
                    wrong.clone()
                };
                t.unbounded_send(Ok(
                    json!({"jsonrpc":"2.0","id":message["id"],"result":result}).to_string(),
                ))
                .unwrap()
            }
        };
        let client = async {
            if mode == "current" {
                let mut input: Input = input;
                let out: Output = out;
                let mut results = vec![];
                for (i, m) in ["initialize", "session/load", "session/resume"]
                    .into_iter()
                    .enumerate()
                {
                    local_write(
                        &out,
                        json!({"jsonrpc":"2.0","method":m,"id":i,"params":args(m)}),
                    );
                    let line = input.next().await.unwrap().unwrap();
                    let v = json_lines(line.as_bytes()).next().unwrap().unwrap();
                    assert!(matches!(
                        json_rpc_envelope(&v),
                        JsonRpcEnvelope::Response { .. }
                    ));
                    if i > 0 {
                        results.push(v["result"].clone())
                    }
                }
                return results;
            }
            let lines = Lines::new(out.sink_map_err(io::Error::other), input);
            Client
                .v1()
                .connect_with(lines, async |cx| {
                    cx.send_request(
                        serde_json::from_value::<v1::InitializeRequest>(args("initialize"))
                            .unwrap(),
                    )
                    .block_task()
                    .await?;
                    let results = if mode == "typed" {
                        let load = cx
                            .send_request(
                                serde_json::from_value::<v1::LoadSessionRequest>(args(
                                    "session/load",
                                ))
                                .unwrap(),
                            )
                            .block_task()
                            .await?;
                        let resume = cx
                            .send_request(
                                serde_json::from_value::<v1::ResumeSessionRequest>(args(
                                    "session/resume",
                                ))
                                .unwrap(),
                            )
                            .block_task()
                            .await?;
                        vec![json!(load), json!(resume)]
                    } else {
                        let mut results = vec![];
                        for m in ["session/load", "session/resume"] {
                            results.push(
                                cx.send_request(UntypedMessage::new(m, args(m))?)
                                    .block_task()
                                    .await?,
                            )
                        }
                        results
                    };
                    Ok(results)
                })
                .await
                .unwrap()
        };
        let (_, results) = futures::join!(peer, client);
        let mismatch = results
            .iter()
            .map(|r| r["sessionId"].as_str().is_some_and(|id| id != "s"))
            .collect::<Vec<_>>();
        println!("{mode} load/resume observed={results:?} mismatch={mismatch:?}");
        assert_eq!(mismatch, [mode != "typed"; 2]);
    }
}
```
