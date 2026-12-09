const byId = id => document.getElementById(id);
const dialog = byId('guide');
const intentNames = ['讨论 Discuss', '起草 Draft', '执行 Execute', '评审 Review'];
const status = byId('connectionStatus');
let connected = '';
let connecting;
let returned = false;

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

const condition = 'CSV 包含任务名称和状态。';
const resultTable = '<table><caption>任务列表.csv</caption><thead><tr><th>任务名称</th><th>状态</th></tr></thead><tbody><tr><td>整理任务列表</td><td>已完成</td></tr><tr><td>检查导出文件</td><td>进行中</td></tr></tbody></table>';
const steps = {
  chat: {
    title: '项目聊天', nav: 'navChat', phase: '讨论',
    body: '<div class="message">我想把任务列表导出成 CSV。</div><div class="sheet"><small>Agent</small><p>导出任务名称和状态，保留列表里的顺序。</p></div>',
    actions: [['生成方案', 'plan']]
  },
  plan: {
    title: '审阅方案', nav: 'navChat', phase: '方案',
    body: '<article class="paper"><small>方案</small><h3>导出任务列表</h3><hr><small>验收条件</small><p>' + condition + '</p></article>',
    actions: [['确认方案，创建变更', 'draft']]
  },
  draft: {
    title: '导出任务列表', nav: 'navChange', phase: '待推进',
    body: '<div class="sheet"><small>已确认的方案</small><h3>导出任务列表</h3><p>' + condition + '</p></div>',
    actions: [['推进运行', 'running']]
  },
  running: {
    title: '导出任务列表', nav: 'navChange', phase: '运行中',
    body: '<div class="sheet"><small class="status">运行中</small><h3>正在生成导出文件</h3><p>稍后可以回到这项变更查看结果。</p></div>',
    actions: [['快进到待验收', 'review']]
  },
  review: {
    title: '验收结果', nav: 'navChange', phase: '待验收',
    body: '<div class="sheet"><small>验收条件</small><p>' + condition + '</p>' + resultTable + '</div>',
    actions: [['接受结果', 'done'], ['要求返工', 'rework']]
  },
  rework: {
    title: '重新执行', nav: 'navChange', phase: '返工',
    body: '<div class="sheet"><small>示例反馈</small><h3>请再核对导出顺序</h3><p>Agent 将按原任务列表检查行序。</p></div>',
    actions: [['快进到再次验收', 'review']]
  },
  done: {
    title: '导出任务列表', nav: 'navChange', phase: '已接受',
    body: '<div class="sheet"><small class="status">✓ 已接受</small><h3>任务列表.csv</h3><p>任务名称和状态已通过验收。</p></div>',
    actions: [['查看专项示例', 'group'], ['结束演练', 'end']]
  },
  group: {
    title: '任务导出专项', nav: 'navGroup', phase: '专项',
    body: '<div class="sheet"><small>前序变更 · 运行中</small><h3>生成导出文件</h3><hr><small>等待前序变更</small><h3>添加下载入口</h3></div>',
    actions: [['快进到前序完成', 'dependent']]
  },
  dependent: {
    title: '任务导出专项', nav: 'navGroup', phase: '专项',
    body: '<div class="sheet"><small>前序变更 · 已接受</small><h3>生成导出文件</h3><hr><small class="status">可以推进</small><h3>添加下载入口</h3></div>',
    actions: [['结束演练', 'end']]
  },
  end: {
    title: '示例工作区', nav: 'navChat', phase: '已退出演练',
    body: '', actions: [['重看示例', 'chat']]
  }
};

function renderStep(step) {
  const page = steps[step];
  const stage = byId('stage');
  for (const id of ['navChat', 'navChange', 'navGroup']) {
    byId(id).classList.toggle('current', id === page.nav);
  }
  stage.innerHTML = '<div class="strip">示例演练<small>' + page.phase + '</small></div><section class="scene"><h2 tabindex="-1">' + page.title + '</h2>' + page.body + '<div class="actions"></div></section>';
  if (step === 'review' && returned) {
    stage.querySelector('caption').textContent += ' · 已复核行序';
  }
  for (const [label, target] of page.actions) {
    const button = document.createElement('button');
    button.className = stage.querySelector('.actions').childElementCount ? 'quiet' : 'primary';
    button.textContent = label;
    button.onclick = () => {
      if (target === 'rework') returned = true;
      if (target === 'chat') returned = false;
      renderStep(target);
    };
    stage.querySelector('.actions').append(button);
  }
  if (step !== 'end') {
    const exit = document.createElement('button');
    exit.className = 'quiet';
    exit.textContent = '退出演练';
    exit.onclick = () => renderStep('end');
    stage.querySelector('.strip').append(exit);
  }
  stage.querySelector('h2').focus();
}
byId('enter').onclick = () => {
  dialog.close();
  returned = false;
  renderStep('chat');
};
byId('restart').onclick = () => showSetup('hello');
dialog.addEventListener('cancel', () => {
  clearTimeout(connecting);
  renderStep('end');
});
renderStep('end');
showSetup('hello');
