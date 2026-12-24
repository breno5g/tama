import { proposal } from './describe.js'
import { highlightDiff } from './highlight.js'
import { byId, element, send } from './hub.js'
import { colouredLine, markdown } from './markdown.js'

const isQuestion = request => request.tool_name === 'AskUserQuestion'
let open = []

async function respond(request, card, decision) {
  const feedback = card.querySelector('[role=alert]')
  const buttons = card.querySelectorAll('button')
  buttons.forEach(button => { button.disabled = true })
  feedback.textContent = ''
  const failure = await send(`/api/requests/${request.id}`, decision)
  if (!failure) return
  feedback.textContent = failure
  buttons.forEach(button => { button.disabled = false })
}

function questionFields(question, index) {
  const type = question.multiSelect ? 'checkbox' : 'radio'
  const options = (question.options ?? []).map(option => element('label', { className: 'choice' },
    element('input', { type, name: `q${index}`, value: option.label }),
    element('span', {}, option.label, ...(option.description ? [element('small', {}, option.description)] : []))))
  const other = element('input', { type: 'text', name: `other${index}`, className: 'input', placeholder: 'Outra resposta' })
  other.setAttribute('aria-label', `Outra resposta: ${question.question}`)
  return element('fieldset', { className: 'choices' }, element('legend', { className: 'request-title' }, question.question, ...(question.multiSelect ? [element('small', {}, 'Pode marcar mais de uma.')] : [])), ...options, other)
}

function readAnswers(form, questions) {
  const fields = new FormData(form)
  return Object.fromEntries(questions.map((question, index) => {
    const other = fields.get(`other${index}`).trim()
    const picked = fields.getAll(`q${index}`)
    const chosen = question.multiSelect ? [...picked, other].filter(Boolean) : [other || picked[0] || '']
    return [question.question, chosen.join(', ')]
  }))
}

function questionForm(request, card) {
  const { questions } = request.tool_input
  const form = element('form', {}, ...questions.map(questionFields),
    element('div', { className: 'request-actions stack' }, element('button', { className: 'btn btn-primary' }, 'Responder')))
  form.onsubmit = event => {
    event.preventDefault()
    const answers = readAnswers(form, questions)
    if (Object.values(answers).some(answer => !answer)) {
      card.querySelector('[role=alert]').textContent = questions.length === 1 ? 'Escolha ou escreva uma resposta.' : 'Responda todas as perguntas.'
      return
    }
    respond(request, card, { decision: 'answer', answers })
  }
  return form
}

const LINE = { '+': 'code-diff-line add', '-': 'code-diff-line del', ' ': 'code-diff-line' }

/** The lines of a change to the file at `path`, each wrapping under its own indentation. */
export function diffLines(lines, path = '') {
  const coloured = highlightDiff(lines, path)
  return element('div', { className: 'code-diff' }, ...lines.map(({ sign, text, number = '' }, index) => {
    const code = element('code', {}, ...colouredLine(coloured[index]))
    code.style.setProperty('--indent', Math.max(text.search(/\S/), 0))
    return element('div', { className: LINE[sign] ?? 'code-diff-line' }, element('span', {}, `${number}`), element('i', {}, sign.trim()), code)
  }))
}

function proof(label, ...nodes) {
  const box = element('div', { className: 'request-proof', tabIndex: 0, ariaLabel: label }, ...nodes)
  box.setAttribute('role', 'region')
  return box
}

const head = (title, why) => element('div', { className: 'request-head' }, element('h3', { className: 'request-title' }, ...title), ...(why ? [element('p', { className: 'request-why' }, why)] : []))

function permission(request, card) {
  const button = (label, kind, decision) => element('button', { type: 'button', className: `btn btn-${kind}`, onclick: () => respond(request, card, decision) }, label)
  const { plan } = request.tool_input
  if (request.tool_name === 'ExitPlanMode' && plan) {
    return [
      head(['Aprovar este plano?']),
      proof('Plano', element('div', { className: 'plan' }, ...markdown(plan))),
      element('div', { className: 'request-actions stack' },
        button('Aprovar e aceitar edições', 'primary', { decision: 'allow', mode: 'acceptEdits' }),
        button('Aprovar, revisando cada edição', 'secondary', { decision: 'allow', mode: 'default' }),
        button('Continuar planejando', 'quiet', { decision: 'deny', message: null })),
    ]
  }
  const { title, why, lines, text, rest, allow } = proposal(request)
  const parts = [
    ...(lines ? [diffLines(lines, request.tool_input.file_path)] : []),
    ...(text ? [element('pre', { className: 'request-command' }, text)] : []),
    ...(rest.length ? [element('dl', { className: 'request-rest' }, ...rest.flatMap(([name, value]) => [element('dt', {}, name), element('dd', {}, value)]))] : []),
  ]
  return [
    head(title.map((part, index) => index % 2 ? element('code', {}, part) : part), why),
    ...(parts.length ? [proof('O que ele quer fazer', ...parts)] : []),
    element('div', { className: 'request-actions' }, button('Negar', 'secondary', { decision: 'deny', message: null }), button(allow, 'primary', { decision: 'allow' })),
  ]
}

function requestCard(request) {
  const card = element('article', { className: 'request' })
  card.dataset.id = request.id
  card.dataset.session = request.session_id
  const from = element(request.session_id ? 'a' : 'div', { className: 'status warn' })
  if (request.session_id) from.href = `#/s/${request.session_id}`
  const feedback = element('p', { className: 'request-feedback' })
  feedback.setAttribute('role', 'alert')
  card.append(from, ...(isQuestion(request) ? [questionForm(request, card)] : permission(request, card)), feedback)
  return card
}

/**
 * Shows each request once: with the conversation at `openSession`, or in the list. With `isBeside` the list stays next
 * to the conversation, and there a session that waits is only a row. `nameOf` tells the name of a session.
 */
export function showRequests({ requests }, openSession, isBeside, sessionOf) {
  open = requests
  const cards = new Map([...document.querySelectorAll('article.request')].map(card => [card.dataset.id, card]))
  const ids = new Set(requests.map(({ id }) => id))
  for (const [id, card] of cards) if (!ids.has(id)) card.remove()
  for (const request of requests) {
    // Kept as it is: made again, it would lose a half-typed answer.
    const card = cards.get(request.id) ?? requestCard(request)
    const isHere = Boolean(openSession) && request.session_id === openSession
    const place = byId(isHere ? 'dock-requests' : 'requests')
    if (card.parentNode !== place) place.append(card)
    const session = sessionOf(request.session_id)
    card.hidden = !isHere && Boolean(session) && (isBeside || isQuestion(request))
    const from = card.firstElementChild
    const label = isHere ? 'Espera você' : request.session_id ? [request.project, session?.title].filter(Boolean).join(' · ') : `${request.cwd} pergunta`
    if (from.textContent !== label) from.textContent = label
  }
  byId('waiting').hidden = ![...byId('requests').children].some(card => !card.hidden)
}

/** Keeps the field being written in view: focusing it opens the keyboard, which leaves the card less room. */
function showField() {
  const field = document.activeElement
  if (!field?.matches('.request input[type=text]')) return
  // Not scrollIntoView, which also moves the page. Which of the two scrolls depends on the height.
  for (const box of [field.form, field.closest('#dock-requests')]) {
    if (!box) continue
    const [inner, outer] = [field.getBoundingClientRect(), box.getBoundingClientRect()]
    box.scrollTop += inner.top + inner.height / 2 - outer.top - outer.height / 2
  }
}
document.addEventListener('focusin', showField)
addEventListener('resize', showField)

const ofSession = id => open.filter(request => request.session_id === id)

/** Whether the list has a card to answer it: a question is answered in its conversation. */
export const hasListCard = id => ofSession(id).some(request => !isQuestion(request))

/** Whether a message to this session goes as the "no" to what it asks. */
export const deniesByMessage = id => ofSession(id).length === 1 && !isQuestion(ofSession(id)[0])

export const denyWith = (id, message) => send(`/api/requests/${ofSession(id)[0].id}`, { decision: 'deny', message })
