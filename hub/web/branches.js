import { icon } from './graphics.js'
import { copyText, element, failureOf, request } from './hub.js'

const day = seconds => new Date(seconds * 1000).toLocaleDateString('pt-BR')

function trackText({ upstream, track }) {
  if (!upstream) return 'só neste PC'
  if (track === 'gone') return 'apagada no remoto'
  return track ? track.replace(/ahead (\d+)/, '$1 para enviar').replace(/behind (\d+)/, '$1 para receber') : 'em dia'
}

function checksText({ passed, failed, pending }) {
  if (failed) return `${failed} checks falharam`
  if (pending) return `${pending} checks rodando`
  return passed ? 'checks passaram' : 'sem checks'
}

function pullLink({ number, title, url, is_draft: isDraft, checks }) {
  return element('a', { href: url, target: '_blank', className: checks.failed ? 'has-failed' : '' },
    `PR #${number}${isDraft ? ' (rascunho)' : ''}: ${title} · ${checksText(checks)}`)
}

function branchItem(branch, say) {
  const where = !branch.is_current && branch.folder && `aberta em ${branch.folder}`
  const node = element('li', {}, element('div', {},
    element('strong', {}, branch.name), branch.is_current ? ' · atual' : '',
    element('p', {}, branch.subject),
    element('small', {}, [day(branch.at), trackText(branch), where].filter(Boolean).join(' · '))))
  const copy = () => say(copyText(branch.name) ? `Copiado: ${branch.name}` : 'Não consegui copiar.')
  node.append(element('button', { type: 'button', className: 'icon-btn touch bare', title: 'Copiar o nome', ariaLabel: `Copiar o nome de ${branch.name}`, onclick: copy }, icon('copy')))
  return node
}

function worktreeForm(dir, say) {
  const branch = element('input', { name: 'branch', required: true, placeholder: 'feat/minha-ideia', autocapitalize: 'off', spellcheck: false })
  const button = element('button', {}, 'Criar e abrir o Claude')
  const form = element('form', {}, element('label', {}, 'Nome da branch', branch), button)
  const post = async (path, body) => {
    const response = await request(path, { method: 'POST', body: JSON.stringify(body) })
    if (!response.ok) throw new Error(await failureOf(response))
    return response.json()
  }
  form.onsubmit = async event => {
    event.preventDefault()
    button.disabled = true
    say('Criando…')
    try {
      const { path } = await post('/api/git/worktrees', { dir, branch: branch.value.trim() })
      say(`Criada em ${path}. Abrindo…`)
      location.hash = `#/p/${(await post('/api/panes', { cwd: path, program: 'claude' })).id}`
    } catch (error) {
      say(error.message)
    }
    button.disabled = false
  }
  return element('details', {}, element('summary', {}, 'Trabalhar numa branch em outra pasta (worktree)'),
    element('p', {}, 'Cria a branch, se não existir, numa pasta ao lado desta. O que está aberto aqui não muda.'), form)
}

/** The local branches and, a moment later, their pull requests. */
export async function showBranches(box, dir, { load, isCurrent, say }) {
  const branches = await load('/api/git/branches')
  if (!isCurrent()) return undefined
  const items = new Map(branches.map(branch => [branch.name, branchItem(branch, say)]))
  const about = element('p', { role: 'status', className: 'quiet' }, 'Procurando pull requests…')
  box.replaceChildren(worktreeForm(dir, say), about, element('ul', { className: 'branches' }, ...items.values()))
  load('/api/git/pulls').then(pulls => {
    pulls.forEach(pull => items.get(pull.branch)?.firstChild.append(pullLink(pull)))
    const others = pulls.filter(pull => !items.has(pull.branch))
    about.textContent = pulls.length ? '' : 'Nenhum pull request aberto.'
    if (others.length) box.append(element('h2', {}, 'PRs de outras branches'), element('ul', { className: 'branches' }, ...others.map(pull => element('li', {}, pullLink(pull)))))
  }, error => { about.textContent = /gh auth login/.test(error.message) ? 'Para ver os pull requests, rode “gh auth login” no PC.' : `Sem os pull requests: ${error.message}` })
  return branches.find(branch => branch.is_current)?.name
}
