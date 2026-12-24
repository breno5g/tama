// Exploration (temporary): one phone, with the real styles and made-up conversations.
import { dotsSvg } from '../../hub/web/dots.js'
import { stateSymbolSvg } from '../../hub/web/state-symbol.js'
import { PETS } from '../../hub/web/pets.js'
import { choice, choose, play } from './play.js'
import { POSES } from './poses.js'

const stage = new URLSearchParams(location.search).get('stage') ?? 'now'
const NAME = 'Cleide'
const glyph = path => `<svg width="18" height="18" viewBox="0 0 16 16" aria-hidden="true"><path fill-rule="evenodd" d="${path}"/></svg>`
const NEXT = 'M5.6 13.4 4.2 12l4-4-4-4 1.4-1.4L11 8z'
const BACK = 'M10.4 2.6 11.8 4 7.8 8l4 4-1.4 1.4L5 8z'
const SEARCH = 'M7 1.5a5.5 5.5 0 0 1 4.4 8.8l3.2 3.2-1.4 1.4-3.2-3.2A5.5 5.5 0 1 1 7 1.5zm0 2a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z'
const PC = 'M1.5 2.5h13v9h-13zm1.7 1.7v5.6h9.6V4.2zM5 12.8h6v1.5H5z'
const OPTIONS = 'M1.5 4h7.1a2.2 2.2 0 0 1 4.2 0h1.7v1.6h-1.7a2.2 2.2 0 0 1-4.2 0H1.5zM1.5 10.4h1.7a2.2 2.2 0 0 1 4.2 0h7.1V12H7.4a2.2 2.2 0 0 1-4.2 0H1.5z'

const [A, B, C] = [
  ['Dar vida à mascote do hub', 'tama · feat/hub * · Vou começar pelas poses'],
  ['Corrigir o fuso horário no relatório semanal de vendas', 'relatorios · main · Os testes passaram nos dois fusos'],
  ['Migrar os testes para o Vitest', 'loja · chore/vitest · Faltam três arquivos'],
]
/** What the hub knows at each moment, the pose of today (app.js, showPulse) and the new one. */
const MOMENTS = {
  waiting: { live: 1, waits: true, rows: { 'Ao vivo': [[B, 'running', 5]], Prontas: [[C, 'done', 3, '12 min']] }, now: 'busy', mood: 'alert' },
  working: { live: 2, rows: { 'Ao vivo': [[A, 'running', 4], [B, 'running', 5]], Prontas: [[C, 'done', 3, '12 min']] }, now: 'busy', mood: 'work' },
  success: { live: 0, rows: { Prontas: [[A, 'done', 4, 'agora'], [B, 'done', 5, '8 min'], [C, 'done', 3, '12 min']] }, now: 'nap', mood: 'happy', title: 'Terminou agora', note: A[0], gain: '+5 XP' },
  failed: { live: 0, rows: { Falharam: [[A, 'failed', 4, 'agora']], Prontas: [[B, 'done', 5, '8 min'], [C, 'done', 3, '12 min']] }, now: 'nap', mood: 'worried', title: '1 conversa falhou', note: A[0] },
  tired: { live: 1, rows: { 'Ao vivo': [[A, 'running', 9]], Prontas: [[B, 'done', 5, '8 min'], [C, 'done', 3, '12 min']] }, now: 'busy', mood: 'tired', note: 'Limite de 5 horas em 92%' },
  quiet: { live: 0, rows: { Prontas: [[A, 'done', 4, '14 min'], [B, 'done', 5, '22 min'], [C, 'done', 3, '26 min']] }, now: 'nap', mood: 'nap' },
}
MOMENTS.love = { ...MOMENTS.quiet, mood: 'love' }

const REQUEST = `<section class="group"><h2 class="nav-section">Espera você</h2><div id="requests"><article class="request">
  <div class="status warn">tama · ${A[0]}</div>
  <div class="request-head"><h3 class="request-title">Editar <code>graphics.js</code></h3></div>
  <div class="request-proof"><pre class="request-command">- setPet(live ? 'busy' : 'nap')
+ setPet(moodOf(state))</pre></div>
  <div class="request-actions"><button class="btn btn-secondary">Negar</button><button class="btn btn-primary">Permitir edição</button></div>
</article></div></section>`

const row = ([[title, meta], kind, lit, when = '']) => `<div class="list-row">${stateSymbolSvg(lit, kind, '')}<span class="list-row-title">${title}</span><span class="list-row-meta">${meta}</span><span class="list-row-end">${when}</span></div>`

function pulse(moment) {
  const isNow = stage === 'now'
  const { live, waits } = moment
  const title = (!isNow && moment.title) || (live ? 'ao vivo' : 'Nada ao vivo')
  const note = (!isNow && moment.note) || (waits ? '1 pedido espera você' : live ? 'nenhum espera você' : 'Você pode sossegar também.')
  const canvas = '<canvas id="pet"></canvas>'
  const gain = stage === 'grow' && moment.gain ? ` · ${moment.gain}` : ''
  return `<div id="pulse" class="${isNow ? '' : 'new'} ${live ? '' : 'quiet'}">
    ${isNow ? canvas : `<button class="pet-touch" aria-label="Fazer carinho">${canvas}</button>`}
    ${live ? `<span id="live-number">${dotsSvg(`${live}`, 34, 'var(--color-accent-text)', 'var(--color-dot-unlit)')}</span>` : ''}
    <div><strong id="live-title">${title}</strong><span id="live-note">${note}</span>
    ${stage === 'grow' ? `<br><a class="to-house" href="?stage=house">${NAME} · nível 8${gain}${glyph(NEXT)}</a>` : ''}</div>
  </div>`
}

const list = moment => `<main id="home" class="pane">
  <header class="app-bar"><h1 class="app-bar-text"><span class="wordmark">tama</span></h1>${[[SEARCH, 'Buscar'], [PC, 'Computador'], [OPTIONS, 'Ajustes']].map(([path, name]) => `<button class="icon-btn touch" aria-label="${name}">${glyph(path)}</button>`).join('')}</header>
  <div class="pane-body">${pulse(moment)}
    <div class="segmented" style="margin:0 var(--space-4) var(--space-1)"><label class="is-selected">Conversas</label><label>Terminais</label></div>
    ${moment.waits ? REQUEST : ''}
    ${Object.entries(moment.rows).map(([title, rows]) => `<section class="group"><h2 class="nav-section">${title}</h2><div class="list">${rows.map(row).join('')}</div></section>`).join('')}
  </div>
  <footer class="list-foot"><button class="btn btn-secondary block">Nova conversa</button></footer></main>`

const LIT = Math.round(395 / 800 * 24)
const house = () => `<main class="pane page" style="background:var(--color-surface)">
  <header class="app-bar"><a class="icon-btn touch" href="?stage=grow" aria-label="Voltar para a lista">${glyph(BACK)}</a><h1 class="app-bar-text">Casa</h1></header>
  <div class="pane-body">
    <div class="house"><button class="pet-touch" aria-label="Fazer carinho"><canvas id="pet"></canvas></button><h2>${NAME}</h2><p>Nível 8 · com você há ${DAYS} dias</p></div>
    <div class="card xp"><p><strong>395 XP</strong><span>faltam 405 para o nível 9</span></p><div class="meter-bar">${Array.from({ length: 24 }, (_, i) => `<i${i < LIT ? ' class="on"' : ''}></i>`).join('')}</div></div>
    <h2 class="nav-section">Hoje</h2>
    <div class="card gains"><div><span>14 turnos concluídos</span><b>+70</b></div><div><span>3 commits</span><b>+30</b></div><div><span>1 carinho</span><b>+5</b></div></div>
    <h2 class="nav-section">Ficar junto</h2>
    <div class="care"><button class="btn btn-secondary" id="care">Fazer carinho</button><button class="btn btn-secondary">Jogar jokenpô</button></div>
  </div></main>`
const DAYS = Math.floor((Date.now() / 1000 - 1787351277) / 86400)

function show() {
  const { moment: name, pet, theme } = choice()
  document.documentElement.dataset.theme = theme
  const moment = MOMENTS[name]
  document.body.innerHTML = stage === 'house' ? house() : list(moment)
  const canvas = document.getElementById('pet')
  const scale = { now: 3, house: 8 }[stage] ?? 4
  if (stage === 'now') return play(canvas, PETS[pet][moment.now], scale)
  // The room to jump stays outside the place of the pet, so nothing around it moves.
  canvas.style.margin = `${-4 * scale}px ${-2 * scale}px 0`
  play(canvas, POSES[pet][moment.mood], scale)
  let back
  const care = () => {
    choose({ isAuto: false })
    clearTimeout(back)
    play(canvas, POSES[pet].love, scale)
    back = setTimeout(() => canvas.isConnected && play(canvas, POSES[pet][moment.mood], scale), 2880)
  }
  document.querySelector('.pet-touch').onclick = care
  document.getElementById('care')?.addEventListener('click', care)
}
addEventListener('message', show)
show()
