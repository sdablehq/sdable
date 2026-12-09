const byId = id => document.getElementById(id);
const dialog = byId('guide');
const intentNames = ['讨论 Discuss', '起草 Draft', '执行 Execute', '评审 Review'];
const status = byId('connectionStatus');
let connected = '';
let connecting;

for (const name of intentNames) {
  const row = document.createElement('label');
  row.className = 'intent';
  row.textContent = name;
  const select = document.createElement('select');
  for (const option of ['使用默认配置', '标准模型', '快速模型']) {
    select.add(new Option(option));
  }
  row.append(select);
  byId('intentRows').append(row);
}

function updateConnection() {
  clearTimeout(connecting);
  byId('agent').disabled = false;
  byId('connect').disabled = false;
  const ready = connected === byId('agent').value;
  status.textContent = ready ? connected + ' 已连接（模拟）' : '使用示例连接体验配置流程。';
  byId('connect').textContent = ready ? '配置意图' : '模拟连接';
}

function showSetup(view) {
  const hello = view === 'hello';
  byId('hello').hidden = !hello;
  byId('setup').hidden = hello;
  byId('connection').hidden = view !== 'connection';
  byId('intents').hidden = view !== 'intents';
  byId('connectionStep').classList.toggle('active', view === 'connection');
  byId('intentStep').classList.toggle('active', view === 'intents');
  if (!dialog.open) dialog.showModal();
  const title = hello ? byId('guideTitle') : byId(view).querySelector('h2');
  title.tabIndex = -1;
  if (!title.id) title.id = view + 'Title';
  dialog.setAttribute('aria-labelledby', title.id);
  title.focus();
  updateConnection();
}

byId('agent').onchange = updateConnection;
byId('connect').onclick = () => {
  if (connected === byId('agent').value) {
    byId('defaultAgent').textContent = connected;
    showSetup('intents');
    return;
  }
  status.textContent = '正在模拟连接…';
  byId('agent').disabled = true;
  byId('connect').disabled = true;
  connecting = setTimeout(() => {
    connected = byId('agent').value;
    updateConnection();
    byId('connect').focus();
  }, 550);
};
dialog.querySelectorAll('[data-view]').forEach(button => {
  button.onclick = () => showSetup(button.dataset.view);
});
