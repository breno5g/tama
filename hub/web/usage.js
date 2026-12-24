import { byId, element, failureOf, projectName, request } from './hub.js'
import { runsOutAt, totals } from './usage-numbers.js'

const HEALTH_EVERY_MS = 3_000
const HOUR = 3_600
const WINDOWS = [['five_hour', '5 horas', 5 * HOUR], ['seven_day', '7 dias', 7 * 24 * HOUR]]
const usage = byId('usage')
const health = byId('health')
const unit = byId('usage-unit')
const period = byId('usage-period')
let prompts = new Map()
let latest

/** So that an expensive session can be recognized. */
export function followPrompts(sessions) {
  prompts = new Map(sessions.map(session => [session.id, session.last_prompt]))
}

const dollars = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'USD' })
const compact = new Intl.NumberFormat('pt-BR', { notation: 'compact', maximumFractionDigits: 1 })
const percent = value => `${Math.round(value)}%`
const moment = seconds => new Date(seconds * 1000).toLocaleString('pt-BR', { weekday: 'short', hour: '2-digit', minute: '2-digit' })

async function load(path) {
  const response = await request(path)
  if (!response.ok) throw new Error(await failureOf(response))
  return response.json()
}

function meter(value, max, label) {
  return element('meter', { value, max: max || 1, ariaLabel: label })
}

function showLimits(limits) {
  const now = Date.now() / 1000
  const known = WINDOWS.filter(([name]) => limits[name])
  byId('limits').replaceChildren(...known.map(([name, title, length]) => {
    const { used_percentage: used, resets_at: resetsAt } = limits[name]
    const end = runsOutAt(limits[name], length, now)
    return element('li', {}, element('span', {}, title), element('strong', {}, percent(used)), meter(used, 100, `${title}: ${percent(used)} usado`),
      element('small', {}, `Renova ${moment(resetsAt)}.${end ? ` Neste ritmo, acaba ${moment(end)}.` : ''}`))
  }))
  byId('limits-status').textContent = known.length ? ''
    : 'Limites do plano ainda desconhecidos. Eles chegam com a próxima resposta do Claude, depois de rodar "tama-hub limits on" no PC.'
}

const valueOf = spent => unit.value === 'cost' ? spent.cost : spent.tokens
const write = spent => unit.value === 'tokens' ? `${compact.format(spent.tokens)} tokens`
  : spent.is_priced || spent.cost ? `${dollars.format(spent.cost)}${spent.is_priced ? '' : ' + modelo sem preço'}` : 'modelo sem preço'

function dayName(daysAgo) {
  if (daysAgo === 0) return 'Hoje'
  const day = new Date()
  day.setDate(day.getDate() - daysAgo)
  return day.toLocaleDateString('pt-BR', { weekday: 'short', day: '2-digit', month: '2-digit' })
}

function rows(entries, name) {
  const max = Math.max(...entries.map(([, spent]) => valueOf(spent)), 0)
  return entries.map(([key, spent]) => element('li', {},
    element('span', {}, name(key)), element('span', {}, write(spent)), meter(valueOf(spent), max, `${name(key)}: ${write(spent)}`)))
}

/** A column for each day, today at the right. A tap says how much one was. */
function showDays(spent) {
  const count = Number(period.value)
  const max = Math.max(...[...spent.values()].map(valueOf), 0) || 1
  const none = { cost: 0, tokens: 0, is_priced: true }
  const note = byId('usage-day')
  const box = byId('usage-days')
  box.replaceChildren(...Array.from({ length: count }, (_, index) => {
    const daysAgo = count - 1 - index
    const day = spent.get(daysAgo) ?? none
    const text = `${dayName(daysAgo)}: ${write(day)}`
    const bar = element('i')
    bar.style.height = `${100 * valueOf(day) / max}%`
    const button = element('button', { type: 'button', ariaLabel: text, title: text, onclick: () => {
      note.textContent = text
      for (const other of box.children) other.setAttribute('aria-pressed', other === button)
    } }, bar)
    button.setAttribute('aria-pressed', false)
    return button
  }))
  box.lastChild.click()
}

const bySize = ([, a], [, b]) => valueOf(b) - valueOf(a)

function render() {
  if (!latest) return
  const { days, sessions } = latest
  const total = totals(days.map(row => ({ ...row, all: true })), 'all').get(true)
  byId('usage-total').textContent = total ? write(total) : 'Nenhum uso no período.'
  showDays(totals(days, 'days_ago'))
  byId('usage-models').replaceChildren(...rows([...totals(days, 'model')].sort(bySize), model => model.replace(/^claude-/, '')))
  byId('usage-sessions').replaceChildren(...rows(sessions.map(session => [session, session]).sort(bySize), session => {
    const prompt = prompts.get(session.id)
    return `${projectName(session.cwd)}, ${moment(session.last_at)}${prompt ? `: ${prompt.slice(0, 60)}` : ''}`
  }))
}

async function showUsage() {
  const status = byId('usage-status')
  status.textContent = 'Lendo as conversas do PC…'
  const days = period.value
  try {
    const offset = -new Date().getTimezoneOffset() * 60
    const [limits, spent] = await Promise.all([load('/api/limits'), load(`/api/usage?days=${days}&offset_secs=${offset}`)])
    if (days !== period.value) return
    latest = spent
    showLimits(limits)
    render()
    status.textContent = ''
  } catch (error) {
    status.textContent = error.message
  }
}

usage.ontoggle = () => { if (usage.open) showUsage() }
byId('usage-refresh').onclick = showUsage
period.onchange = showUsage
unit.onchange = render

const size = bytes => {
  const units = ['B', 'kB', 'MB', 'GB', 'TB']
  const power = Math.min(Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(1024)), units.length - 1)
  const value = bytes / 1024 ** power
  return `${value.toLocaleString('pt-BR', { maximumFractionDigits: value < 10 && power ? 1 : 0 })} ${units[power]}`
}

const figure = (name, value, ...rest) => element('li', {}, element('span', {}, name), element('strong', {}, value), ...rest)
const spaceItem = (name, { used, total }) => figure(name, percent(100 * used / total), meter(used, total, `${name} em uso`), element('small', {}, `${size(used)} de ${size(total)}`))

function processItem({ pid, name, cpu_percent: cpu, memory }) {
  return element('li', {}, element('span', {}, name, ' ', element('small', {}, String(pid))), element('span', {}, `${percent(cpu)} · ${size(memory)}`))
}

function uptime(seconds) {
  const [days, hours] = [Math.floor(seconds / 86_400), Math.floor(seconds % 86_400 / HOUR)]
  return days ? `${days} d ${hours} h` : `${hours} h ${Math.floor(seconds % HOUR / 60)} min`
}

let isMeasuring = false
async function followHealth() {
  if (isMeasuring) return
  isMeasuring = true
  // Only while someone is looking.
  while (health.open && health.offsetParent && !document.hidden) {
    try {
      const now = await load('/api/health')
      byId('health-now').replaceChildren(
        figure('CPU', percent(now.cpu_percent), meter(now.cpu_percent, 100, 'CPU em uso'), element('small', {}, `ligado há ${uptime(now.uptime_secs)}`)),
        spaceItem('Memória', now.memory),
        ...now.swap.total ? [spaceItem('Swap', now.swap)] : [],
        ...now.disks.map(disk => spaceItem(`Disco ${disk.mount}`, disk)),
        figure('Rede', `${size(now.received)}/s`, element('small', {}, `recebendo; enviando ${size(now.sent)}/s`)))
      byId('health-busiest').replaceChildren(...now.busiest.map(processItem))
      byId('health-largest').replaceChildren(...now.largest.map(processItem))
      byId('health-status').textContent = ''
    } catch (error) {
      byId('health-status').textContent = error.message
    }
    await new Promise(resolve => { setTimeout(resolve, HEALTH_EVERY_MS) })
  }
  isMeasuring = false
}

health.ontoggle = followHealth
// After the page changed to the list, which other listeners do.
addEventListener('hashchange', () => setTimeout(followHealth))
document.addEventListener('visibilitychange', followHealth)
