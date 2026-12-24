import { byId, element, failureOf, request } from './hub.js'

const box = byId('options')
const status = byId('options-status')
const fields = [...box.querySelectorAll('[name]')]

function show(options) {
  for (const field of fields) {
    const value = options[field.name]
    if (field.type === 'checkbox') field.checked = value
    else {
      // Set by hand on the computer, it may be none of the choices.
      if (![...field.options].some(option => option.value === `${value}`)) field.append(element('option', { value }, `A cada ${value} min`))
      field.value = value
    }
  }
}

async function ask(options) {
  try {
    const response = await request('/api/options', options)
    if (!response.ok) throw new Error(await failureOf(response))
    show(await response.json())
    return true
  } catch (error) {
    status.textContent = error.message
    return false
  }
}

box.ontoggle = () => {
  status.textContent = ''
  if (box.open) ask()
}
for (const field of fields) {
  field.onchange = async () => {
    const value = field.type === 'checkbox' ? field.checked : Number(field.value)
    if (await ask({ method: 'POST', body: JSON.stringify({ name: field.name, value }) })) status.textContent = 'Salvo.'
  }
}
