const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e }
const html = (tag, className, inner) => el(tag, { className, innerHTML: inner })
const FOLDER = '<svg viewBox="0 0 16 16"><path d="M1.500 3h5L8 4.800h6.500V13h-13z"/></svg>'
const FILE = '<svg viewBox="0 0 16 16"><path fill-rule="evenodd" d="M3.500 1.500h6l3 3v10h-9zm1.600 1.600v9.800h5.800V5.600H8.400V3.100z"/></svg>'
// By what the file is for, away from green, amber and red, which already mean something.
const FILES = [['src', 'folder', ''], ['total.js', 'code', 'JS'], ['main.rs', 'code', 'RS'], ['estilo.css', 'look', 'CSS'], ['config.toml', 'data', 'TOM'], ['README.md', 'text', 'MD'], ['logo.png', 'image', 'PNG'], ['backup.zip', 'other', 'ZIP']]
const CALM = { dark: { folder: '#a3a19c', code: '#8fb4e0', look: '#c3a5e0', data: '#a9b4c4', text: '#d4c8b0', image: '#e0a3c4', other: '#a3a19c' }, light: { folder: '#66635d', code: '#2f5f96', look: '#6f4796', data: '#4d5b70', text: '#6b5c38', image: '#93406c', other: '#57544e' } }
const LOUD = { dark: { folder: '#5aa9ff', code: '#4cc3ff', look: '#c07bff', data: '#8ea2ff', text: '#f0e2b8', image: '#ff7bc0', other: '#b4b2ad' }, light: { folder: '#1668c7', code: '#006a9e', look: '#7a2fc9', data: '#3f4fc4', text: '#6b5510', image: '#b81d72', other: '#5e5b55' } }
const files = (palette, isBadge) => theme => FILES.map(([name, kind, tag]) => {
  const row = html('div', 'file', `${isBadge ? `<span class="badge">${tag || FOLDER}</span>` : kind === 'folder' ? FOLDER : FILE}<span>${name}</span>`)
  if (palette) row.style.setProperty('--c', palette[theme][kind])
  return row
})
const LINES = [['', '<span class=k>export function</span> total(itens) {'], ['', '  <span class=c>// soma os preços</span>'], ['del', '  <span class=k>return</span> soma(itens, <span class=s>"preco"</span>)'], ['add', '  <span class=k>const</span> taxa = <span class=n>0.05</span>'], ['add', '  <span class=k>return</span> soma(itens, <span class=s>"total"</span>) * taxa'], ['', '}']]
const code = palette => theme => {
  const box = el('div', { className: 'code' }, ...LINES.map(([kind, line]) => html('div', kind, line)))
  for (const [name, value] of Object.entries(palette[theme])) box.style.setProperty(`--${name}`, value)
  return [box]
}
const app = (tokens = {}, bubble = '') => theme => {
  const box = html('div', 'app', `<div class="tabs"><b>Conversas</b><span>Terminais</span></div><div class="row on"><div class="live"><i></i>Desconto no carrinho</div><small>loja-web · main* · ao vivo</small></div><div class="row"><div class="live wait"><i></i>Reserva de estoque</div><small>api-pedidos · espera você</small></div><div class="row"><div class="live fail"><i></i>Backup noturno</div><small>dotfiles · falhou</small></div><div class="chat"><div class="bubble">Aceita um desconto opcional.</div><div>Pronto: o total agora multiplica pela quantidade.</div></div><div class="go">Permitir edição</div>`)
  box.dataset.bubble = bubble
  return Object.assign([box], { tokens: tokens[theme] ?? {} })
}
const accent = (dark, on, light, lightText) => { const rgba = (hex, a) => `${hex}${Math.round(a * 255).toString(16)}`; return {
  dark: { '--color-accent': dark, '--color-accent-text': dark, '--color-on-accent': on, '--color-focus': dark, '--color-tint-selected': rgba(dark, .17) },
  light: { '--color-accent': light, '--color-accent-text': lightText, '--color-focus': lightText, '--color-tint-selected': rgba(light, .11) } } }
const ground = (dark, light, muted) => { const set = ([bg, surface, raised]) => ({ '--color-bg': bg, '--color-surface': surface, '--color-surface-raised': raised }); return { dark: set(dark), light: light ? { ...set(light), '--color-text-muted': muted } : {} } }
const SECTIONS = [
  { id: 'icones', title: 'Ícones de arquivo', why: 'As cores seguem para que serve o arquivo, não a linguagem. Verde, âmbar e vermelho ficam de fora: no tama eles já dizem ao vivo, espera você e falhou.', hint: ['etiqueta'], options: [
    ['atual', 'Como está', 'Só o desenho, em cinza.', files()], ['discreta', 'Discreta', 'O mesmo desenho, com um toque de cor.', files(CALM)],
    ['etiqueta', 'Etiqueta', 'A extensão dentro de um quadrado, como os ícones de Ajustes. Dá para ler sem depender da cor.', files(CALM, true)], ['viva', 'Viva', 'Cores fortes, perto do Moshi.', files(LOUD)]] },
  { id: 'codigo', title: 'Cores do código', why: 'Valem no diff, nos arquivos e nos blocos da conversa. A escolha é a que vem ligada; as outras marcadas podem virar temas em Ajustes.', many: true, hint: ['fria', 'atual', 'semcor'], options: [
    ['atual', 'Atual', 'Texto em verde: some um pouco na linha acrescentada, que também é verde.', code({ dark: { k: '#d5a3f5', s: '#9ad58f', n: '#f0b070' }, light: { k: '#7a1fa2', s: '#0a6b2d', n: '#9a4a00' } })],
    ['fria', 'Fria', 'Azul, areia e lilás. Nada se confunde com o verde e o vermelho do diff.', code({ dark: { k: '#86c5ff', s: '#e5cd9a', n: '#c9b1ff' }, light: { k: '#0b5299', s: '#75490a', n: '#5f37b3' } })],
    ['calma', 'Calma', 'Tons apagados, para ler muito tempo.', code({ dark: { k: '#c9b6d9', s: '#b5c7a8', n: '#d9bfa0' }, light: { k: '#5f4673', s: '#3f5936', n: '#70502c' } })],
    ['semcor', 'Sem cor', 'Palavras da linguagem em negrito; só o diff tem cor.', code({ dark: { k: '#f2f1ee', s: '#bdbbb5', n: '#f2f1ee', kw: 700 }, light: { k: '#161616', s: '#55524c', n: '#161616', kw: 700 } })]] },
  { id: 'temas', title: 'Temas do app', why: 'Cada um tem claro e escuro. Só o destaque e o fundo mudam: espera você continua âmbar, falhou continua vermelho e o diff continua verde e vermelho.', many: true, hint: ['jade', 'noturno', 'oceano'], options: [
    ['jade', 'Jade', 'O de hoje, a cor da família Graticule.', app()],
    ['noturno', 'Noturno', 'Jade sobre preto puro: apaga os pontos da tela OLED. O claro não muda.', app(ground(['#000000', '#0d0e10', '#17181b']))],
    ['oceano', 'Oceano', 'Azul. O mais fácil de separar do verde do diff.', app(accent('#4fa8f0', '#03131f', '#1f6fbd', '#175a9c'))],
    ['violeta', 'Violeta', 'O mais distante das cores de estado.', app(accent('#a78bfa', '#140a2e', '#6d4bd1', '#5a3ab8'))],
    ['areia', 'Areia', 'Jade com fundos mais quentes, dos dois lados.', app(ground(['#15120f', '#1e1a16', '#29241f'], ['#efe8da', '#fbf8f1', '#fbf8f1'], '#5a564e'))]] },
  { id: 'balao', title: 'Seu balão na conversa', why: 'Você disse que podemos pensar em outra cor. Aqui ela vem do tema, bem fraca, para não parecer estado.', hint: ['tinta'], options: [
    ['neutro', 'Neutro', 'Como está.', app()], ['tinta', 'Um toque do tema', 'Acompanha o tema escolhido: jade no Jade, azul no Oceano.', app({}, 'tint')], ['contorno', 'Contorno', 'Sem fundo.', app({}, 'line')]] },
]
const saved = JSON.parse(localStorage.getItem('tama-cores') ?? '{}')
const chosen = id => saved[id] ?? []
for (const { id, title, why, many, hint, options } of SECTIONS) {
  document.querySelector('main').append(el('section', { id }, el('h2', {}, title), el('p', { className: 'why' }, `${why} ${many ? 'Pode marcar várias.' : 'Escolha uma.'}`),
    el('div', { className: 'options' }, ...options.map(([key, name, note, draw]) => {
      const input = el('input', { type: many ? 'checkbox' : 'radio', name: id, value: key, checked: chosen(id).includes(key) })
      input.onchange = () => { saved[id] = [...document.getElementsByName(id)].filter(each => each.checked).map(each => each.value); update() }
      return el('label', { className: 'option' }, el('div', { className: 'head' }, input, el('div', {}, el('h3', {}, name + (hint.includes(key) ? ' · sugiro' : '')), el('p', {}, note))),
        el('div', { className: 'pair' }, ...['dark', 'light'].map(theme => {
          const view = el('div', { className: 'view' }), drawn = draw(theme)
          if (theme === 'light') view.dataset.theme = 'light'
          for (const [token, value] of Object.entries(drawn.tokens ?? {})) view.style.setProperty(token, value)
          view.append(...drawn)
          return view
        })))
    }))))
}
const text = () => ['Escolhas de cor', ...SECTIONS.map(({ id, title, options }) => `${title}: ${options.filter(([key]) => chosen(id).includes(key)).map(([, name]) => name).join(', ') || 'sem escolha'}`)].join('\n')
function update() {
  localStorage.setItem('tama-cores', JSON.stringify(saved))
  document.getElementById('count').textContent = `${SECTIONS.filter(({ id }) => chosen(id).length).length} de ${SECTIONS.length} escolhidos`
}
document.getElementById('accept').onclick = () => { for (const { id, hint } of SECTIONS) { saved[id] = hint; for (const input of document.getElementsByName(id)) input.checked = hint.includes(input.value) } update() }
document.getElementById('copy').onclick = async event => {
  const button = event.currentTarget
  const isCopied = await navigator.clipboard?.writeText(text()).then(() => true, () => false)
  if (!isCopied) { const field = el('textarea', { value: text() }); document.body.append(field); field.select(); document.execCommand('copy'); field.remove() }
  button.textContent = 'Copiado'
  setTimeout(() => { button.textContent = 'Copiar escolhas' }, 1600)
}
update()
