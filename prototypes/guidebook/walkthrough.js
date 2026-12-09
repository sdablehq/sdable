const templates = [
  {
    title: '导出任务列表',
    prompt: '我想把任务列表导出成 CSV。',
    scope: '导出任务名称和状态，保留当前列表顺序。',
    criterion: 'CSV 包含任务名称和状态。',
    evidence: '<table><caption>任务列表.csv</caption><tr><th>任务名称</th><th>状态</th></tr><tr><td>整理任务列表</td><td>已完成</td></tr><tr><td>检查导出文件</td><td>进行中</td></tr></table>'
  },
  {
    title: '保存常用筛选',
    prompt: '我还想保存常用的筛选条件。',
    scope: '将当前筛选保存为一个视图，下次打开时直接使用。',
    criterion: '重新打开「我的待办」后，仍只显示进行中的任务。',
    evidence: '<article class="result-preview"><small>已保存视图</small><h3>我的待办</h3><p>筛选条件　状态 = 进行中</p><hr><p>检查导出文件 <small>进行中</small></p></article>'
  }
];
const stages = ['Draft', 'Running', 'Ready', 'Done'];
const stageLabels = {Draft:'草稿', Running:'运行中', Ready:'待验收', Done:'已接受'};
const plans = [];
const groupMembers = [
  {title:'生成导出文件', scope:'提供可下载的任务列表文件。', criterion:'示例文件包含任务名称和状态。', evidence:templates[0].evidence},
  {title:'添加下载入口', scope:'从任务列表下载已生成的文件。', criterion:'任务列表可以下载任务列表.csv。', evidence:'<div class="result-preview">下载记录　·　任务列表.csv</div>'}
];
let groupPosition = null;
let groupConfirmed = false;
let page = 'board';
let selected = null;
let lastRead = null;
let active = false;
let draftText = null;
const stage = byId('stage');
const reader = byId('reader');
const button = (label, action, css = 'quiet') => {
  const control = document.createElement('button');
  control.className = css;
  control.textContent = label;
  control.onclick = action;
  return control;
};
function node(tag, text, className) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (className) element.className = className;
  return element;
}
function actions(parent) {
  const bar = node('div','','actions');
  parent.append(bar);
  return bar;
}
function allCards() {
  return [...plans.filter(plan => plan.stage), ...(groupConfirmed ? groupMembers : [])];
}
function navigate(target) {
  page = target;
  render();
}
function strip() {
  const bar = node('div','','strip');
  bar.append(node('strong','示例演练'),node('small',connected || '本地示例'),
    button('退出演练', () => { active = false; navigate('end'); }));
  stage.append(bar);
}
function resetWalkthrough() {
  plans.length = 0;
  selected = lastRead = null;
  groupPosition = null;
  groupConfirmed = false;
  groupMembers.forEach(card => { card.stage = null; card.round = 1; });
  draftText = null;
  active = true;
  navigate('chat');
}
function openReader(item, kind = 'plan') {
  byId('bookmarks').replaceChildren();
  const content = byId('readerContent');
  content.replaceChildren();
  if (kind === 'plan') {
    lastRead = item;
    plans.forEach((plan,index) => {
      const tab = button('方案' + (index + 1), () => openReader(plan),'bookmark');
      tab.setAttribute('aria-pressed',String(item === plan));
      byId('bookmarks').append(tab);
    });
  }
  const heading = node('h2',kind === 'group' ? '任务导出专项' : item.title);
  heading.id = 'readerTitle';
  content.append(node('small',kind === 'group' ? '专项' : '方案'), heading);
  if (kind === 'group') {
    content.append(node('p','先生成文件，再为任务列表添加下载入口。'));
    groupMembers.forEach((member,i) => content.append(node('p',(i + 1) + '　' + member.title)));
    actions(content).append(button(groupConfirmed ? '查看专项' : '确认专项', () => {
      if (!groupConfirmed) groupMembers.forEach(member => { member.stage = 'Draft'; });
      groupConfirmed = true;
      reader.close();
      navigate('initiative');
    },'primary'));
  } else {
    content.append(node('p',item.scope),node('small','验收条件'),node('p',item.criterion));
    actions(content).append(button(item.stage ? '在看板中查看' : '确认方案，创建变更', () => {
      item.stage ??= 'Draft';
      selected = item;
      reader.close();
      navigate('board');
    },'primary'));
  }
  if (!reader.open) reader.showModal();
}
byId('closeReader').onclick = () => reader.close();
function pill(parent, item, kind) {
  const isGroup = kind === 'group';
  const label = isGroup ? '专项' : '方案';
  const title = isGroup ? '任务导出专项' : item.title;
  const control = button('▤　' + label, () => openReader(item,kind),'pill');
  control.title = label + ' · ' + title;
  control.setAttribute('aria-label',control.title);
  control.setAttribute('aria-haspopup','dialog');
  const line = node('div','','pill-line');
  const confirmed = isGroup ? groupConfirmed : item.stage;
  line.append(control,node('small',confirmed ? '此版本已确认' : '已登记'));
  parent.append(line);
}
function addPlan(text) {
  const template = templates.find(example => example.prompt === text);
  const plan = template ? {...template} : {
    title:text, prompt:text, scope:text,
    criterion:'示例结果保留本次请求的内容。'
  };
  plans.push({...plan,stage:null,round:1});
  draftText = null;
  render();
  stage.querySelector('.turn:last-of-type')?.scrollIntoView({block:'nearest'});
}
function chat() {
  const heading = node('div','','section-head');
  heading.append(node('h2','任务列表改进'));
  if (plans.length) heading.append(button('方案 · ' + plans.length, () => openReader(lastRead || plans[0]),'pill'));
  stage.append(heading);
  const log = node('div','','transcript');
  stage.append(log);
  const turns = [...plans];
  if (groupPosition !== null) turns.splice(groupPosition,0,null);
  for (const plan of turns) {
    const turn = node('article','','turn');
    const prompt = plan?.prompt ?? '把导出文件和下载入口作为一个专项推进。';
    const reply = plan?.scope ?? '按依赖顺序安排两项变更。';
    turn.append(node('p',prompt,'message'),node('small',connected || 'Agent'),node('p',reply));
    pill(turn,plan,plan ? 'plan' : 'group');
    log.append(turn);
  }
  const next = templates.find(example => !plans.some(plan => plan.prompt === example.prompt));
  const form = document.createElement('form');
  form.className = 'composer';
  const field = document.createElement('textarea');
  field.rows = 2;
  field.setAttribute('aria-label','示例消息');
  field.placeholder = '继续这场对话…';
  field.value = draftText ?? (next?.prompt ?? '');
  const send = button('生成方案',undefined,'primary');
  send.type = 'submit';
  send.disabled = !field.value.trim();
  field.oninput = () => { draftText = field.value; send.disabled = !draftText.trim(); };
  form.onsubmit = event => { event.preventDefault(); if (field.value.trim()) addPlan(field.value.trim()); };
  const bar = actions(form);
  if (plans.length && groupPosition === null) {
    const group = button('体验专项',() => { groupPosition = plans.length; render(); openReader(null,'group'); });
    group.type = 'button';
    bar.append(group);
  }
  bar.append(send);
  form.prepend(field);
  stage.append(form);
  if (plans.length > 1) stage.append(node('p','选一个方案跟进。','hint'));
}
function board() {
  stage.append(node('h2','变更看板'));
  const grid = node('div','','lanes');
  for (const lane of stages) {
    const column = node('section','','lane');
    column.dataset.lane = lane;
    const cards = allCards().filter(card => card.stage === lane);
    const title = node('h3',lane);
    title.append(node('small',stageLabels[lane] + ' · ' + cards.length));
    column.append(title);
    cards.forEach(card => {
      const tile = button(card.title,() => { selected = card; render(); },'tile');
      tile.classList.toggle('selected',card === selected);
      column.append(tile);
    });
    grid.append(column);
  }
  stage.append(grid);
  if (selected?.stage) detail(selected);
  else actions(stage).append(button('回到项目聊天',() => navigate('chat')));
}
function move(card, next) {
  card.stage = next;
  selected = card;
  navigate('board');
}
function detail(card) {
  const panel = node('article','','sheet detail');
  panel.append(node('small',stageLabels[card.stage]),node('h3',card.title));
  const bar = actions(panel);
  if (card.stage === 'Draft') {
    const waiting = card === groupMembers[1] && groupMembers[0].stage !== 'Done';
    panel.insertBefore(node('p',waiting ? '等待「生成导出文件」完成。' : card.scope),bar);
    if (!waiting) bar.append(button('推进运行',() => move(card,'Running'),'primary'));
  }
  if (card.stage === 'Running') {
    panel.insertBefore(node('p',card.round > 1 ? '正在按反馈复核。' : 'Agent 正在执行，可以先回到聊天。'),bar);
    bar.append(button('快进到待验收',() => move(card,'Ready'),'primary'));
  }
  if (card.stage === 'Ready' || card.stage === 'Done') {
    panel.insertBefore(node('p',card.criterion),bar);
    const result = node('div',card.prompt || '');
    if (card.evidence) result.innerHTML = card.evidence;
    panel.insertBefore(result,bar);
    if (card.round > 1) panel.insertBefore(node('small','已按反馈复核'),bar);
    if (card.stage === 'Ready') bar.append(
      button('接受结果',() => move(card,'Done'),'primary'),
      button('要求返工',() => { card.round++; move(card,'Running'); })
    );
  }
  bar.append(button('回到原对话',() => navigate('chat')));
  if (groupMembers.includes(card)) bar.append(button('查看专项',() => navigate('initiative')));
  stage.append(panel);
}
function initiative() {
  stage.append(node('h2','专项'));
  if (groupPosition === null) {
    stage.append(node('p','从同一场对话提出一组有依赖的工作。'));
    actions(stage).append(button('在聊天中生成专项',() => { groupPosition = plans.length; navigate('chat'); openReader(null,'group'); },'primary'));
    return;
  }
  const panel = node('article','','sheet');
  panel.append(node('h3','任务导出专项'));
  if (!groupConfirmed) panel.append(button('审阅专项',() => openReader(null,'group'),'primary'));
  else groupMembers.forEach((member,index) => {
    if (index) panel.append(node('small','↓　完成前项后可推进'));
    const tile = button(member.title,() => { selected = member; navigate('board'); },'tile');
    tile.append(node('small',stageLabels[member.stage]));
    panel.append(tile);
  });
  stage.append(panel);
}
function render() {
  stage.replaceChildren();
  document.querySelectorAll('[data-page]').forEach(control => {
    control.disabled = !active;
    control.classList.toggle('current',control.dataset.page === page);
  });
  if (active) strip();
  if (page === 'chat') chat();
  if (page === 'board') board();
  if (page === 'initiative') initiative();
  if (page === 'end') {
    stage.append(node('h2','演练已结束'));
    actions(stage).append(button('重新体验',resetWalkthrough,'primary'));
  }
}
document.querySelectorAll('[data-page]').forEach(control => {
  control.onclick = () => navigate(control.dataset.page);
});
byId('enter').onclick = () => { dialog.close(); resetWalkthrough(); };
byId('restart').onclick = () => showSetup('hello');
dialog.addEventListener('cancel',() => { clearTimeout(connecting); if (!active) navigate('end'); });
render();
showSetup('hello');
