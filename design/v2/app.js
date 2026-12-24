// Protótipo com dados inventados. O endereço guarda o estado: #screen=chat&scene=edit&theme=dark&view=term&code=1
const SCENES = ['edit', 'command', 'question', 'plan', 'script', 'working', 'done', 'calm', 'offline', 'empty'];
const app = document.getElementById('app');
const state = { screen: 'home', scene: 'edit', theme: 'dark', view: 'chat', code: '', tab: 'changes', pick: '', note: '', page: '', sheet: '', file: '', staged: true };
const esc = text => text.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);

const ICONS = {
  back: 'M10.4 2.6 11.8 4 7.8 8l4 4-1.4 1.4L5 8z', next: 'M5.6 13.4 4.2 12l4-4-4-4 1.4-1.4L11 8z',
  search: 'M7 1.5a5.5 5.5 0 0 1 4.4 8.8l3.2 3.2-1.4 1.4-3.2-3.2A5.5 5.5 0 1 1 7 1.5zm0 2a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z',
  options: 'M1.5 4h7.1a2.2 2.2 0 0 1 4.2 0h1.7v1.6h-1.7a2.2 2.2 0 0 1-4.2 0H1.500zM1.5 10.400h1.700a2.200 2.200 0 0 1 4.200 0h7.100V12H7.400a2.200 2.200 0 0 1-4.200 0H1.500z',
  terminal: 'M2.400 3 7.400 8l-5 5L1 11.600 4.600 8 1 4.400zM8 11.200h7V13H8z',
  chat: 'M2 2h12v9H8l-4 3.500V11H2zm1.800 1.800v5.400h8.400V3.800z',
  code: 'M3 1.500h2v3h3v2H5v3H3v-3H0v-2h3zM8 11.500h8v2H8zM10 4.500h6v2h-6z',
  pc: 'M1.5 2.500h13v9h-13zm1.700 1.700v5.600h9.600V4.200zM5 12.800h6v1.500H5z', down: 'M2.600 5.600 4 4.200l4 4 4-4 1.400 1.400L8 11z', close: 'M3.400 2 8 6.600 12.600 2 14 3.400 9.400 8l4.600 4.600-1.400 1.400L8 9.400 3.400 14 2 12.600 6.600 8 2 3.400z', check: 'M6.200 12.800 1.800 8.400l1.400-1.400 3 3 6.600-6.600 1.400 1.400z', more: 'M7 2.500h2v2H7zM7 7h2v2H7zM7 11.500h2v2H7z',
  up: 'M2.600 10.400 4 11.800l4-4 4 4 1.400-1.400L8 5z', enter: 'M12 3h2v7H6v2.800L1.800 9 6 5.200V8h6z',
  plus: 'M7 2h2v5h5v2H9v5H7V9H2V7h5z', send: 'M8 1.800 13.500 7.300l-1.400 1.400L9 5.600V14H7V5.600L3.900 8.700 2.500 7.300z',
  mic: 'M8 1a2.500 2.500 0 0 1 2.500 2.500v4a2.500 2.500 0 0 1-5 0v-4A2.500 2.500 0 0 1 8 1zM3 7.500h1.600a3.400 3.400 0 0 0 6.800 0H13a5 5 0 0 1-4.200 4.900V15H7.200v-2.600A5 5 0 0 1 3 7.500z',
};
const glyph = name => `<svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true"><path fill-rule="evenodd" d="${ICONS[name]}"/></svg>`;
const iconButton = (name, label, act, extra = '', key = '') => `<button class="icon-btn touch ${extra}" data-key="${key}" aria-label="${label}" title="${label}" data-act="${act}">${glyph(name)}</button>`;

const DIFF = [
  [' ', 12, 'export function total(itens, desconto = 0) {'],
  ['-', 13, '  return itens.reduce((soma, item) => soma + item.preco, 0)'],
  ['+', 13, '  const soma = itens.reduce((acc, item) => acc + item.preco * item.quantidade, 0)'],
  ['+', 14, '  return soma * (1 - desconto)'], [' ', 15, '}'],
];
const TEST = [
  [' ', 8, "test('soma os preços', () => {"], [' ', 9, '  expect(total([{ preco: 10, quantidade: 1 }])).toBe(10)'], [' ', 10, '})'],
  ['+', 11, "test('multiplica pela quantidade', () => {"], ['+', 12, '  expect(total([{ preco: 10, quantidade: 3 }])).toBe(30)'], ['+', 13, '})'],
];
const delta = lines => { const count = mark => lines.filter(line => line[0] === mark).length;
  return `<span class="delta" aria-label="${count('+')} linhas a mais, ${count('-')} a menos"><b>+${count('+')}</b> <s>−${count('-')}</s></span>`; };
const isEdited = () => !['edit', 'question', 'plan'].includes(state.scene) && !state.note;
const changed = () => [['test/total.test.js', TEST], ...(isEdited() ? [['src/total.js', DIFF]] : [])];
const diff = lines => `<div class="code-diff">${lines.map(([mark, number, text]) => `<div class="code-diff-line ${{ '+': 'add', '-': 'del' }[mark] ?? ''}"><span>${number}</span><i>${mark.trim()}</i><code style="--indent:${text.search(/\S|$/)}">${esc(text)}</code></div>`).join('')}</div>`;

const waiting = () => ['edit', 'command', 'question', 'plan'].includes(state.scene);
const META = { edit: 'quer editar src/total.js', command: 'quer enviar para o GitHub', question: 'fez uma pergunta', plan: 'tem um plano', working: 'editando src/total.js', script: 'editando src/total.js', done: 'terminou há 1 min', calm: 'terminou há 40 min', offline: 'visto às 10:42' };
const sessions = () => {
  const loja = { id: 'loja', title: 'Desconto por quantidade no carrinho', project: 'loja-web', lit: 6, kind: waiting() ? 'you' : ['working', 'script'].includes(state.scene) ? 'running' : 'done', meta: META[state.scene], end: waiting() ? 'agora' : '' };
  if (loja.kind === 'done') loja.lit = 9;
  const live = state.scene !== 'calm';
  const all = [loja,
    { title: 'Reserva de estoque que nunca expira', project: 'api-pedidos', lit: live ? 4 : 9, kind: live ? 'running' : 'done', meta: live ? 'rodando os testes' : 'terminou há 1 h', end: live ? '3 min' : '' },
    { title: 'Migrar o blog para o Astro 6', project: 'site-pessoal', lit: live ? 2 : 9, kind: live ? 'running' : 'done', meta: live ? 'lendo 14 arquivos' : 'terminou há 2 h', end: live ? '48 s' : '' },
    { title: 'Backup noturno do servidor de casa', project: 'scripts', lit: 3, kind: 'failed', meta: 'parou: disco cheio', end: '02:10' },
    { title: 'Limpar aliases antigos do zsh', project: 'dotfiles', lit: 9, kind: 'done', meta: 'terminou ontem', end: '' }];
  // Sem conexão nada pode dizer que está ao vivo: jade vira cinza e o tempo some.
  return state.scene === 'offline' ? all.map(s => s.kind === 'running' ? { ...s, kind: 'pending', end: '' } : s) : all;
};
const KINDS = { you: 'espera você', running: 'ao vivo', failed: 'falhou', done: 'pronta', pending: 'último estado conhecido' };
const row = s => `<button class="list-row ${s.id && innerWidth >= 700 && state.screen !== 'page' ? 'is-selected' : ''}" data-act="open">${stateSymbolSvg(s.lit, s.kind, KINDS[s.kind])}<span class="list-row-title">${s.title}</span><span class="list-row-meta">${s.project} · ${s.meta}</span><span class="list-row-end">${s.end}</span></button>`;
const group = (title, items) => items.length ? `<section class="group"><h2 class="nav-section">${title}</h2><div class="list">${items.map(row).join('')}</div></section>` : '';

const PRIMARY = { edit: 'Permitir edição', command: 'Permitir envio' };
const actions = () => `<div class="request-actions"><button class="btn btn-secondary" data-act="deny">Negar</button><button class="btn btn-primary" data-act="allow">${PRIMARY[state.scene]}</button></div>`;
const CHOICES = [['Centavos', 'Inteiro: 1990 vale R$ 19,90. Soma sem erro.'], ['Reais', 'Decimal: 19.90. Mais fácil de ler, soma com erro.'], ['Texto', 'Guarda "19.90" e converte antes de calcular.']];
const request = where => {
  const from = where === 'home' ? 'loja-web · Desconto por quantidade' : 'Espera você';
  const head = (title, why) => `<div class="request-head"><div class="status warn">${from}</div><h3 class="request-title">${title}</h3>${why ? `<p class="request-why">${why}</p>` : ''}</div>`;
  if (state.scene === 'edit') return `<article class="request">${head('Editar <code>src/total.js</code>?')}<div class="request-proof" tabindex="0" aria-label="O que muda">${diff(DIFF)}</div>${actions()}</article>`;
  if (state.scene === 'command') return `<article class="request">${head('Enviar 2 commits para o GitHub?', 'Outras pessoas passam a ver a branch.')}<div class="request-proof"><pre class="request-command">git push origin feat/desconto</pre></div>${actions()}</article>`;
  if (state.scene === 'plan') return `<article class="request">${head('Aprovar este plano?')}<div class="request-proof plan" tabindex="0" aria-label="Plano"><ol><li>Escrever um teste que falha com quantidade maior que 1.</li><li>Multiplicar preço por quantidade em <code>src/total.js</code>.</li><li>Aceitar <code>desconto</code> de 0 a 1, com 0 como padrão.</li><li>Rodar todos os testes e mostrar o resultado.</li></ol></div><div class="request-actions stack"><button class="btn btn-primary" data-act="allow">Aprovar e aceitar edições</button><button class="btn btn-secondary" data-act="allow">Aprovar, revisando cada edição</button><button class="btn btn-quiet" data-act="deny">Continuar planejando</button></div></article>`;
  return `<article class="request">${head('Em que formato o preço deve ser guardado?')}<div class="choices" role="radiogroup" aria-label="Formato do preço">${CHOICES.map(([name, why], i) => `<button class="choice" role="radio" aria-checked="${state.pick === String(i)}" data-act="pick" data-pick="${i}">${name}<small>${why}</small></button>`).join('')}</div><div class="request-actions"><button class="btn btn-primary" data-act="allow" ${state.pick === '' ? 'disabled' : ''}>Responder</button></div></article>`;
};

const list = () => {
  const bar = `<header class="app-bar"><div class="app-bar-text"><span class="wordmark">tama</span></div>${iconButton('search', 'Buscar conversa', 'go', '', 'buscar')}${iconButton('pc', 'Computador', 'go', '', 'computador')}${iconButton('options', 'Ajustes', 'go', '', 'ajustes')}</header>`;
  const foot = (label = 'Nova conversa', kind = 'secondary') => `<footer class="list-foot"><button class="btn btn-${kind} block" data-act="sheet" data-key="nova">${label}</button></footer>`;
  if (state.scene === 'empty') return `${bar}<div class="pane-body"><div class="empty-state"><canvas data-pet="nap" data-scale="4" role="img" aria-label="Coruja dormindo"></canvas><h1 class="title">Nenhuma conversa aberta</h1><p>Abra o Claude no computador, ou comece uma conversa daqui.</p></div></div>${foot('Nova conversa', 'primary')}`;
  const all = sessions(), of = kind => all.filter(s => s.kind === kind), live = of('running').length;
  const offline = state.scene === 'offline';
  const count = offline ? '' : live
    ? `<div class="live-count"><canvas data-pet="busy" data-scale="3" role="img" aria-label="Coruja atenta"></canvas><span data-dots="${live}" data-size="34"></span><div><strong>ao vivo</strong><span>${waiting() || state.scene === 'script' ? '1 espera você' : 'nenhuma espera você'}</span></div></div>`
    : '<div class="live-count quiet"><canvas data-pet="nap" data-scale="3" role="img" aria-label="Coruja dormindo"></canvas><div><strong>Nada ao vivo</strong><span>Você pode sossegar também.</span></div></div>';
  const notice = offline ? '<div class="group"><div class="notice danger" style="margin:0 8px"><div class="notice-title">Sem conexão com o computador</div><p class="notice-body">A lista é das 10:42. O que estava rodando lá continua rodando.</p><button class="btn btn-secondary" data-act="retry">Tentar de novo</button></div></div>' : '';
  const script = state.scene === 'script' ? `<section class="group"><h2 class="nav-section">Espera você</h2><article class="request"><div class="request-head"><div class="status warn">deploy.sh pergunta</div><h3 class="request-title">Publicar a versão 2.4.0?</h3><p class="request-why">O script espera a sua resposta para continuar.</p></div><div class="request-actions"><button class="btn btn-secondary" data-act="allow">Não</button><button class="btn btn-primary" data-act="allow">Publicar</button></div></article></section>` : '';
  const others = script + (offline ? group('Última lista', all) : `${waiting() ? innerWidth < 700 ? `<section class="group"><h2 class="nav-section">Espera você</h2>${request('home')}</section>` : group('Espera você', of('you')) : ''}${group('Ao vivo', of('running'))}${group('Falharam', of('failed'))}${group('Prontas', of('done'))}`);
  const more = `<section class="group" style="padding-bottom:16px"><h2 class="nav-section">Mais</h2><div class="list">${[['quadro', 'Quadro', 'uma coluna por estado'], ['avisos', 'Avisos e tarefas', '1 erro · 1 tarefa em andamento'], ['arquivadas', 'Arquivadas', '12 conversas']].map(([page, title, meta]) => `<button class="list-row plain ${state.page === page && innerWidth >= 700 ? 'is-selected' : ''}" data-act="go" data-key="${page}"><span class="list-row-title">${title}</span><span class="list-row-meta">${meta}</span><span class="list-row-end">${glyph('next')}</span></button>`).join('')}</div></section>`;
  return `${bar}<div class="pane-body">${count}${notice}${others}${more}</div>${foot()}`;
};

const tools = (label, items) => `<details class="tool"><summary><span>${label}</span>${glyph('next')}</summary><ul>${items.map(i => `<li>${esc(i)}</li>`).join('')}</ul></details>`;
const editedFile = (name, lines) => `<details class="tool"><summary><span>Editou ${name}</span>${delta(lines)}${glyph('next')}</summary>${diff(lines)}</details>`;
const thread = () => {
  const s = state.scene;
  const past = `<div class="mine">O total do carrinho ignora a quantidade. Corrige e aceita um desconto opcional.</div>
    ${tools('Leu 3 arquivos e rodou 1 comando', ['Leu src/total.js', 'Leu src/carrinho.js', 'Leu test/total.test.js', '$ npm test'])}
    <p>Achei: <code>total()</code> soma só o <code>preco</code>. Vou multiplicar pela quantidade e aplicar o desconto no fim, para arredondar uma vez só. Comecei por um teste que falha.</p>
    ${editedFile('test/total.test.js', TEST)}`;
  const edited = editedFile('src/total.js', DIFF);
  if (s === 'edit') return past;
  if (s === 'plan') return `<div class="mine">O total do carrinho ignora a quantidade. Planeja antes de mexer.</div>${tools('Leu 3 arquivos', ['Leu src/total.js', 'Leu src/carrinho.js', 'Leu test/total.test.js'])}<p>O erro está só em <code>total()</code>. Montei um plano curto.</p>`;
  if (s === 'question') return `${past}<p>Antes de corrigir, preciso saber como o preço é guardado.</p>`;
  if (['working', 'script'].includes(s)) return `${past}${edited}<div class="working"><canvas data-pet="busy" data-scale="2" role="img" aria-label="Coruja atenta"></canvas><span>Rodando os testes, 12 s</span></div>`;
  if (s === 'command') return `${past}${edited}${tools('Rodou 2 comandos', ['$ npm test', '$ git commit -m "fix: total considera a quantidade"'])}<p>Os 14 testes passaram. Falta enviar a branch.</p>`;
  if (state.note) return `${past}<p>${state.note}</p>`;
  return `${past}${edited}${tools('Rodou os testes: 14 passaram', ['$ npm test', '14 passed, 0 failed'])}<p>Pronto. O total agora considera a quantidade, e <code>desconto</code> vai de 0 a 1. Quem já chamava sem desconto não precisa mudar nada.</p>`;
};
const TERM = {
  edit: `<span class="m">●</span> Achei: total() soma só o preco.\n\n<b>Edit file</b>  src/total.js\n<span class="d">13 -  return itens.reduce((soma, item) =&gt; soma + item.preco, 0)</span>\n<span class="a">13 +  const soma = itens.reduce((acc, item) =&gt; acc + item.preco * item.quantidade, 0)\n14 +  return soma * (1 - desconto)</span>\n\nDo you want to make this edit to <b>total.js</b>?\n<b>❯ 1. Yes</b>\n  2. Yes, allow all edits this session\n  3. No\n\n<span class="m">esc to cancel</span>`,
  command: `<span class="m">●</span> 14 passed, 0 failed\n\n<b>Bash command</b>\n  git push origin feat/desconto\n\nDo you want to proceed?\n<b>❯ 1. Yes</b>\n  2. No`,
  question: `Em que formato o preço deve ser guardado?\n\n<b>❯ 1. Centavos</b>\n     <span class="m">Inteiro: 1990 vale R$ 19,90.</span>\n  2. Reais\n  3. Texto`,
  working: `<span class="a">●</span> Update(src/total.js)\n  <span class="m">⎿ 2 additions, 1 removal</span>\n<span class="a">●</span> Bash(npm test)\n  <span class="m">⎿ Running…</span>\n\n<span class="w">✻ Pondering… (12s)</span>`,
  done: `<span class="a">●</span> Bash(npm test)\n  <span class="m">⎿ 14 passed, 0 failed</span>\n\n● Pronto. O total agora considera a quantidade.\n\n❯ <span class="m">faça o commit</span>`,
};
// Num painel estreito ficam as sete teclas mais usadas; as outras aparecem quando há largura e sempre em "Mais teclas".
const KEYS = { up: 'Cima', down: 'Baixo', back: 'Esquerda', next: 'Direita', enter: 'Enter' };
const key = (name, extra = '') => `<button class="key ${extra}" data-act="none" aria-label="${KEYS[name] ?? name}">${KEYS[name] ? glyph(name) : name}</button>`;
const keys = () => `<div class="keys" role="toolbar" aria-label="Teclas"><div>${key('Esc')}${key('Tab')}${key('Ctrl')}${key('Alt', 'extra')}</div><div>${key('up')}${key('down')}${key('back', 'extra')}${key('next', 'extra')}</div><div>${key('enter')}<button class="key" data-act="sheet" data-key="mais" aria-label="Mais teclas">${glyph('more')}</button></div></div>`;
const composer = placeholder => `<form class="composer" data-form>${iconButton('plus', 'Anexar e atalhos', 'sheet', '', 'anexar')}<textarea rows="1" aria-label="Mensagem para o Claude" placeholder="${placeholder}"></textarea>${iconButton('mic', 'Ditar', 'sheet', '', 'ditado')}<button class="icon-btn touch send" aria-label="Enviar" title="Enviar" hidden>${glyph('send')}</button></form>`;
const main = () => {
  if (state.screen === 'page') return PAGES[state.page]();
  if (state.scene === 'empty') return '<div class="pane-body"><div class="empty-state" style="padding-top:30vh"><p>A conversa que você abrir aparece aqui.</p></div></div>';
  const term = state.view === 'term', offline = state.scene === 'offline', codeOpen = state.code || state.screen === 'code';
  const bar = `<header class="app-bar">${iconButton('back', 'Voltar para a lista', 'home', 'list-back')}<button class="app-bar-text" data-act="sheet" data-key="conversa" aria-label="Desconto por quantidade no carrinho: opções da conversa"><span class="app-bar-title"><span>Desconto por quantidade no carrinho</span>${glyph('down')}</span><div class="app-bar-meta">loja-web · feat/desconto<span class="wide-only"> · 62% de contexto livre</span></div></button>${iconButton(term ? 'chat' : 'terminal', term ? 'Ver como conversa' : 'Ver o terminal', 'view')}${iconButton('code', 'Mudanças no código', 'code').replace('class', `aria-pressed="${Boolean(codeOpen)}" class`)}</header>`;
  if (term) return `${bar}<div class="pane-body" tabindex="0"><pre class="term">${TERM[state.scene] ?? TERM.done}</pre></div><div class="key-bar">${keys()}</div>`;
  const dock = offline ? '<div class="status danger" style="padding:12px 4px">Sem conexão. Dá para ler, mas não para responder.</div>'
    : `${waiting() ? request('chat') : ''}${state.scene === 'done' && !state.note ? '<button class="btn btn-secondary block suggestion" data-act="commit">Faça o commit</button>' : ''}${composer(waiting() ? 'Ou diga o que fazer diferente' : state.scene === 'working' ? 'Entra na fila' : 'Mensagem para o Claude')}`;
  return `${bar}<div class="pane-body" data-thread tabindex="0"><div class="thread">${thread()}</div></div><div class="dock">${dock}</div>`;
};
const code = () => `<header class="app-bar">${iconButton('back', 'Voltar para a conversa', 'code')}<div class="app-bar-text"><h2 class="app-bar-title"><span>Código</span></h2><div class="app-bar-meta">feat/desconto${state.tab !== 'changes' ? '' : changed().length === 1 ? ' · 1 arquivo mudado' : ` · ${changed().length} arquivos mudados`}</div></div></header>
  <div class="pane-body"><div style="padding:12px 16px"><div class="segmented" role="radiogroup" aria-label="O que mostrar">${[['changes', 'Mudanças'], ['files', 'Arquivos'], ['history', 'Histórico'], ['branches', 'Branches']].map(([id, name]) => `<button role="radio" aria-checked="${state.tab === id}" class="${state.tab === id ? 'is-selected' : ''}" data-act="tab" data-tab="${id}">${name}</button>`).join('')}</div></div>
  ${state.tab === 'changes' ? changed().map(([name, lines]) => `<div class="file-head"><label><input type="checkbox" ${state.staged ? 'checked' : ''} aria-label="${name} entra no commit"><span>${name}</span></label>${delta(lines)}${iconButton('more', `Opções de ${name}`, 'sheet', 'bare', 'arquivo')}</div><div class="file-diff">${diff(lines)}</div>`).join('') + `<div style="padding:0 16px">${button('Comentar uma linha', 'secondary block', act('sheet', 'comentar'))}</div>`
    : codeTab()}</div>`;

// shortcut: os tokens são em px, então a letra maior é aplicada elemento a elemento; no app isso pede tokens em rem.
function scaleText() {
  const by = [.875, 1, 1.1875, 1.375][CHOSEN.texto];
  if (by === 1) return;
  const sizes = [...app.querySelectorAll('*')].filter(el => !el.closest('svg')).map(el => { const style = getComputedStyle(el); return [el, parseFloat(style.fontSize), parseFloat(style.lineHeight)]; });
  for (const [el, size, height] of sizes) { el.style.fontSize = `${size * by}px`; if (height) el.style.lineHeight = `${height * by}px`; }
}

function render() {
  document.documentElement.dataset.theme = state.theme;
  const scrolls = [...app.querySelectorAll('.pane-body')].map(body => [body.closest('.pane').className, body.scrollTop]);
  const focused = app.contains(document.activeElement) ? document.activeElement.dataset : null;
  const place = [state.screen, state.page, state.scene, state.view].join(), same = place === lastPlace;
  lastPlace = place;
  app.dataset.screen = state.screen;
  app.classList.toggle('full', state.screen === 'page' && FULL.includes(state.page));
  app.classList.toggle('with-code', Boolean(state.code) && state.scene !== 'empty' && state.screen !== 'page');
  const divider = (which, label) => `<div class="divider ${which}" role="separator" aria-orientation="vertical" aria-label="${label}" tabindex="0" data-divider="${which}"></div>`;
  app.innerHTML = `<section class="pane pane-list" aria-label="Conversas">${list()}</section>${divider('first', 'Largura da lista')}<main class="pane pane-main">${main()}</main>${divider('second', 'Largura do código')}<aside class="pane pane-code" aria-label="Código">${code()}</aside>${state.sheet ? sheet() : ''}`;
  app.querySelectorAll('[data-pet]').forEach(c => playPet(c, c.dataset.pet, Number(c.dataset.scale)));
  drawAll(app);
  scaleText();
  const body = app.querySelector('[data-thread]');
  if (body) body.scrollTop = body.scrollHeight;
  // Com pouca altura quem rola é o painel inteiro (ver mobile.css).
  const pane = app.querySelector('.pane-main');
  if (body) pane.scrollTop = pane.scrollHeight;
  if (same) for (const [pane, top] of scrolls) { const now = app.querySelector(`.${pane.split(' ')[1]} .pane-body`); if (now) now.scrollTop = top; }
  const dialog = app.querySelector('.sheet');
  if (dialog) (dialog.querySelector('[aria-checked="true"]') ?? dialog).focus();
  else if (focused?.key) app.querySelector(`[data-act="${focused.act}"][data-key="${focused.key}"]`)?.focus();
}
let lastPlace = '', opener = '';
const set = changes => { Object.assign(state, changes); render(); };
const isPhone = () => innerWidth < 700;
let timer;
const finish = () => { clearTimeout(timer); set({ scene: 'working', note: '' }); timer = setTimeout(() => set({ scene: 'done' }), 2600); };
const ACTS = {
  open: () => set({ screen: 'chat', page: '', sheet: '' }), home: () => set({ screen: 'home', page: '', code: '' }),
  go: el => set({ screen: 'page', page: el.dataset.key, sheet: '' }), sheet: el => { if (!state.sheet) opener = el.dataset.key; set({ sheet: el.dataset.key }); },
  close: () => { set({ sheet: '' }); app.querySelector(`[data-act="sheet"][data-key="${opener}"]`)?.focus(); },
  toggle: el => { SWITCHES[el.dataset.key] = !SWITCHES[el.dataset.key]; render(); },
  choose: el => { const [key, value] = el.dataset.key.split('='); CHOSEN[key] = Number(value); if (key === 'tema') state.theme = ['dark', 'light', 'dark'][value]; set({ sheet: '' }); },
  source: el => isPhone() ? set({ screen: 'code', tab: el.dataset.key, sheet: '', page: '' }) : set({ screen: 'chat', code: '1', tab: el.dataset.key, sheet: '', page: '' }),
  terminal: () => set({ screen: 'chat', view: 'term', page: '', sheet: '' }),
  view: () => set({ view: state.view === 'term' ? 'chat' : 'term' }),
  code: () => isPhone() ? set({ screen: state.screen === 'code' ? 'chat' : 'code' }) : set({ code: state.code ? '' : '1' }),
  tab: el => set({ tab: el.dataset.tab, file: '' }), file: el => set({ file: el.dataset.key }), pick: el => set({ pick: el.dataset.pick }),
  allow: finish, commit: finish, retry: () => set({ scene: 'edit' }),
  deny: () => set({ scene: 'done', note: 'Certo, não mexi em src/total.js. O que você prefere que eu faça?' }),
};
app.addEventListener('click', event => { const el = event.target.closest('[data-act]'); if (el) ACTS[el.dataset.act]?.(el); });
app.addEventListener('input', event => { const form = event.target.closest('[data-form]'); if (!form) return; const has = Boolean(event.target.value.trim()); form.querySelector('.send').hidden = !has; form.querySelector('[aria-label="Ditar"]').hidden = has; });
app.addEventListener('submit', event => { event.preventDefault(); finish(); });

const LIMITS = { first: ['--width-list', 260, 420, 1], second: ['--width-code', 300, 620, -1] };
const resize = (which, width) => { const [name, min, max] = LIMITS[which]; document.documentElement.style.setProperty(name, `${Math.max(min, Math.min(max, innerWidth - 360, width))}px`); };
const widthOf = which => app.querySelector(which === 'first' ? '.pane-list' : '.pane-code').getBoundingClientRect().width;
app.addEventListener('pointerdown', event => {
  const which = event.target.dataset?.divider; if (!which) return;
  event.preventDefault(); event.target.setPointerCapture(event.pointerId);
  event.target.onpointermove = move => resize(which, which === 'first' ? move.clientX : innerWidth - move.clientX);
  event.target.onpointerup = event.target.onpointercancel = () => { event.target.onpointermove = null; };
});
app.addEventListener('keydown', event => {
  const which = event.target.dataset?.divider, step = { ArrowLeft: -16, ArrowRight: 16 }[event.key];
  if (event.key === 'Escape' && state.sheet) { ACTS.close(); return; }
  if (which && step) { event.preventDefault(); resize(which, widthOf(which) + step * LIMITS[which][3]); }
});
function fromAddress() {
  clearTimeout(timer);
  const wanted = Object.fromEntries(new URLSearchParams(location.hash.slice(1)));
  Object.assign(state, { screen: 'home', view: 'chat', code: '', pick: '', note: '', tab: 'changes', page: '', sheet: '', file: '' }, wanted);
  if (!SCENES.includes(state.scene)) state.scene = 'edit';
  if (state.texto) CHOSEN.texto = Number(state.texto);
  render();
}
addEventListener('hashchange', fromAddress);
let wasPhone = isPhone();
addEventListener('resize', () => { if (wasPhone !== isPhone()) { wasPhone = isPhone(); render(); } });
fromAddress();
