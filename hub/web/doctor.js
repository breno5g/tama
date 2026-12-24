import { byId, element, failureOf, request } from './hub.js'

const box = byId('connection-part')
const status = byId('doctor-status')
/** By the name the hub gives each: what it is, what it means when it works, and what to do when it does not. */
const CHECKS = {
  hub: ['Hub', 'Responde neste PC.', 'No PC, veja o motivo com: journalctl --user -u tama-hub'],
  service: ['Serviço', 'Sobe com o PC, nesta versão.', 'No PC, rode: tama-hub service install'],
  tailscale: ['Tailscale', 'Os aparelhos chegam ao PC por ele.', 'No PC, rode: tailscale up. Se continuar: tama-hub service install'],
  hooks: ['Claude Code', 'As conversas falam com o hub.', 'No PC, rode tama-hub setup e reinicie as conversas abertas.'],
  devices: ['Aparelhos', 'Há aparelhos com acesso.', 'Para dar acesso a um, rode no PC: tama-hub pair'],
  tmux: ['tmux', 'Dá para escrever nas conversas.', 'Instale o tmux no PC: sem ele, só dá para ler.'],
  git: ['git', 'Dá para rever o código.', 'Instale o git no PC.'],
  curl: ['curl', 'O Claude Code avisa o hub com ele.', 'Instale o curl no PC.'],
  presence: ['Você no PC', 'Fim de turno não avisa enquanto você usa o PC.', 'O hub só percebe isso no GNOME. Aqui, todo fim de turno avisa.'],
}
const KIND = { works: 'ok', optional: '', broken: 'danger' }
const WORDS = { works: 'funciona', optional: 'opcional', broken: 'com problema' }

function item(name, kind, note) {
  return element('li', { className: `check status ${KIND[kind]}` }, element('span', {}, element('strong', {}, name, element('span', { className: 'read' }, `, ${WORDS[kind]}`)), element('small', {}, note)))
}

async function ask(path) {
  const response = await request(path)
  if (!response.ok) throw new Error(await failureOf(response))
  return response.json()
}

async function check() {
  const button = byId('doctor-again')
  button.disabled = true
  status.textContent = 'Conferindo…'
  try {
    const start = performance.now()
    await ask('/api/options')
    const wait = Math.round(performance.now() - start)
    const found = await ask('/api/doctor')
    const broken = found.filter(({ status: kind }) => kind === 'broken')
    // What needs something first, and the rest as it comes.
    const sorted = [...broken, ...found.filter(each => !broken.includes(each))]
    byId('doctor-checks').replaceChildren(
      item('Este aparelho', 'works', `O PC respondeu em ${wait} ms.`),
      ...sorted.map(({ name, status: kind }) => {
        const [title, works, fix] = CHECKS[name] ?? [name, '', '']
        return item(title, kind, kind === 'works' ? works : fix)
      }))
    status.textContent = broken.length ? `${broken.length} ${broken.length === 1 ? 'problema' : 'problemas'} para resolver no PC.` : 'Tudo certo.'
  } catch (error) {
    byId('doctor-checks').replaceChildren()
    status.textContent = `${error.message} Confira se o PC está ligado e se o Tailscale está ativo neste aparelho.`
  }
  button.disabled = false
}

box.ontoggle = () => { if (box.open) check() }
byId('doctor-again').onclick = check
