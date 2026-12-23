import { byId, element, projectName, send } from './hub.js'
import { markdown } from './markdown.js'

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
  const options = (question.options ?? []).map(option =>
    element('label', {},
      element('input', { type, name: `q${index}`, value: option.label }),
      ` ${option.label}`,
      option.description ? element('small', {}, ` — ${option.description}`) : ''))
  const other = element('input', { type: 'text', name: `other${index}`, placeholder: 'Outra resposta' })
  other.setAttribute('aria-label', `Outra resposta: ${question.question}`)
  return element('fieldset', {}, element('legend', {}, question.question), ...options, other)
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
    element('div', { className: 'buttons' }, element('button', {}, 'Responder')))
  form.onsubmit = event => {
    event.preventDefault()
    const answers = readAnswers(form, questions)
    if (Object.values(answers).some(answer => !answer)) {
      card.querySelector('[role=alert]').textContent = 'Responda todas as perguntas.'
      return
    }
    respond(request, card, { decision: 'answer', answers })
  }
  return form
}

function permission(request, card) {
  const { tool_name, tool_input } = request
  const isPlan = tool_name === 'ExitPlanMode' && tool_input.plan
  const reason = element('input', { type: 'text', placeholder: isPlan ? 'O que mudar no plano (opcional)' : 'Motivo para negar (opcional)' })
  reason.setAttribute('aria-label', reason.placeholder)
  const button = (label, decision) => element('button', { onclick: () => respond(request, card, decision()) }, label)
  const deny = button(isPlan ? 'Continuar planejando' : 'Negar', () => ({ decision: 'deny', message: reason.value.trim() || null }))
  if (isPlan) {
    return [
      element('div', { className: 'plan', tabIndex: 0 }, ...markdown(tool_input.plan)),
      reason,
      element('div', { className: 'buttons' },
        deny,
        button('Aprovar, revisando edições', () => ({ decision: 'allow', mode: 'default' })),
        button('Aprovar e aceitar edições', () => ({ decision: 'allow', mode: 'acceptEdits' }))),
    ]
  }
  const detail = tool_name === 'Bash' ? tool_input.command : JSON.stringify(tool_input, null, 2)
  return [
    element('pre', { className: 'wrap', tabIndex: 0 }, detail),
    reason,
    element('div', { className: 'buttons' }, deny, button('Permitir', () => ({ decision: 'allow' }))),
  ]
}

function requestCard(request, cwd) {
  const card = element('article', {}, element('p', {}, element('strong', {}, projectName(cwd)), ` · ${request.tool_name}`))
  card.dataset.id = request.id
  card.dataset.session = request.session_id
  const isQuestion = request.tool_name === 'AskUserQuestion'
  card.append(...(isQuestion ? [questionForm(request, card)] : permission(request, card)))
  const feedback = element('p')
  feedback.setAttribute('role', 'alert')
  card.append(feedback)
  return card
}

// Open cards are kept as they are: rebuilding them would erase a half-typed answer.
export function showRequests({ sessions, requests }, openSession) {
  const cwdOf = Object.fromEntries(sessions.map(session => [session.id, session.cwd]))
  const open = new Set(requests.map(request => request.id))
  const shown = new Set()
  for (const card of [...byId('requests').children]) {
    if (open.has(card.dataset.id)) shown.add(card.dataset.id)
    else card.remove()
  }
  byId('requests').append(...requests
    .filter(request => !shown.has(request.id))
    .map(request => requestCard(request, cwdOf[request.session_id] ?? '')))
  for (const card of byId('requests').children) {
    card.hidden = Boolean(openSession) && card.dataset.session !== openSession
  }
}
