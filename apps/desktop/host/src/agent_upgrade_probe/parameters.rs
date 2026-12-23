use super::*;
use crate::commands::node_runtime;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::Listener;

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let script = root.join(format!("{step}.mjs"));
    fs::write(&script,r#"import fs from 'node:fs';
import {createInterface} from 'node:readline';
const dir=new URL('./',import.meta.url);
const file=name=>new URL(name,dir);
const tier=process.env.TEST_TIER||'A';
fs.appendFileSync(file('calls'),tier+':'+process.argv[2]+'\n');
if(process.argv[2]==='models'){
 if(tier==='A'&&fs.existsSync(file('hold'))){
  fs.writeFileSync(file('entered'),'');
  const until=Date.now()+18000;
  while(fs.existsSync(file('hold')) && Date.now()<until) await new Promise(r=>setTimeout(r,10));
  if(fs.existsSync(file('reject'))){console.log(JSON.stringify({error:{message:'stale A'}})); process.exit(1);}
 }
 console.log(JSON.stringify({models:[{id:'same',parameters:[{id:'speed',values:[{value:tier}]}]}]}));
}else if(process.argv[2]==='serve'){
 createInterface({input:process.stdin}).on('line',line=>{
 const {id}=JSON.parse(line);
 console.log(JSON.stringify({id,result:{}}));
 });
}else if(process.argv[2]==='status') console.log(JSON.stringify({checked:true,isAuthenticated:true}));
else console.log('1.0.0');
"#).unwrap();
    let next = root.join("node");
    fs::write(
        &next,
        "#!/bin/sh\nTEST_TIER=B exec \"$SDABLE_TEST_NODE\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755)).unwrap();
    state
        .agent_availability_confirmations
        .verified()
        .unwrap()
        .commit(
            serde_json::from_value(
                json!({"entries":{"cursor:cursor-sdk":{"command":script,"version":"1.0.0"}}}),
            )
            .unwrap(),
        )
        .unwrap();
    let changes = Arc::new(AtomicUsize::new(0));
    let count = changes.clone();
    app.listen("sdable-agent-catalog-changed", move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let load = || async {
        if step == "intent" {
            agent_model_discovery::load_agent_intent_model_parameters(
                app.clone(),
                app.state(),
                "cursor".into(),
                "same".into(),
            )
            .await
        } else {
            agent_model_discovery::load_agent_draft_model_parameters(
                app.clone(),
                app.state(),
                "isolated".into(),
                "cursor".into(),
                uuid::Uuid::new_v4().to_string(),
                agents::AgentPermissionMode::RequestApproval,
                "same".into(),
                None,
                None,
            )
            .await
        }
    };
    let tier = || {
        state.agent_metadata.lock().unwrap().entries["cursor"].models[0]
            .default_service_tier
            .clone()
            .unwrap()
    };
    let select = |path: PathBuf| {
        node_runtime::select_node_runtime(
            app.clone(),
            state.clone(),
            Some(path.display().to_string()),
        )
    };
    let connect = || async {
        agent_connection::prepare_agent_target(app.clone(), app.state(), "cursor".into())
            .await
            .unwrap();
        agent_model_discovery::ensure_agent_models(app.clone(), app.state(), "cursor".into())
            .await
            .unwrap();
    };
    for reject in [false, true] {
        drive(app, async {
            if reject {
                select(PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").unwrap()))
                    .await
                    .unwrap();
                fs::write(root.join("reject"), "").unwrap();
            }
            connect().await;
            assert_eq!(tier(), "A");
            fs::write(root.join("hold"), "").unwrap();
            let old = load();
            tokio::pin!(old);
            while !root.join("entered").exists() {
                tokio::select! {result=&mut old=>panic!("A returned early: {result:?}"),_=tokio::time::sleep(Duration::from_millis(10))=>{}}
            }
            select(next.clone()).await.unwrap();
            connect().await;
            load().await.unwrap();
            assert_eq!(tier(), "B");
            let before = changes.load(Ordering::SeqCst);
            fs::remove_file(root.join("hold")).unwrap();
            let result = old.await;
            let emitted = changes.load(Ordering::SeqCst) - before;
            print_record(
                "lateParameters",
                json!({"command":step,"oldFailure":reject,"rejected":result.is_err(),"model":"same","currentTier":tier(),"extraEvents":emitted}),
            );
            assert_eq!(tier(), "B");
            let Err(crate::response::CommandError::Failure(error)) = result else {
                panic!("expected stale request rejection")
            };
            assert!(
                error.technical_detail.contains("retry explicitly"),
                "{error:?}"
            );
            assert_eq!(emitted, 0);
            fs::remove_file(root.join("entered")).unwrap();
            if reject {
                fs::remove_file(root.join("reject")).unwrap();
            }
        });
    }
}
