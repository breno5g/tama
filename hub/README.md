# tama-hub

A central dos agentes: roda no PC, acompanha todas as sessões do Claude Code e
deixa responder permissões, perguntas e planos de fora do terminal. Nas sessões
dentro do tmux, também dá para ler a conversa, mandar mensagem, parar o turno e
usar o terminal. O cliente é uma página que o próprio hub serve; o
[app Android](../android/README.md) acrescenta notificações.

O diálogo continua aparecendo no terminal: vale quem responder primeiro. Sem
resposta, ou com o hub desligado, o Claude Code segue como se ele não existisse.
Nada é aprovado sozinho.

## Rodando

```bash
cargo install --path .        # instala o tama-hub em ~/.cargo/bin
tama-hub setup                # adiciona os hooks ao settings.json do Claude Code (com backup)
tama-hub service install      # roda em segundo plano e sobe com o sistema (systemd)
tama-hub pair                 # QR code que conecta o celular, pelo app ou pelo navegador
```

Sem o serviço, `tama-hub` roda no terminal. Depois de atualizar o código, repita
os três primeiros comandos: o `setup` troca os hooks antigos e o `service install`
reinicia o hub. Sessões já abertas só enxergam os hooks novos depois de reiniciadas.

Para desfazer: `tama-hub uninstall` tira só os nossos hooks e
`tama-hub service uninstall` para o serviço.

O QR code vale uma vez, por 10 minutos. Quem o ler, dentro do seu Tailscale,
pode aprovar comandos **e digitar nas suas sessões**, o que equivale a usar este PC.

## Aparelhos

Para conectar outro sem ir ao PC, abra **Ajustes › Aparelhos com acesso › Adicionar aparelho**
em um que já tem acesso. Ele mostra o mesmo QR code do `tama-hub pair`, e o link para copiar.

Cada aparelho pareado tem o próprio acesso. Para ver e tirar, abra **Aparelhos com
acesso** na página ou, no PC:

```bash
tama-hub devices        # lista
tama-hub revoke <id>    # tira um; ele é desconectado na hora
tama-hub revoke all     # tira todos e troca o acesso compartilhado
```

Perdeu o celular? Use `revoke all`: quem usou o terminal por ele pode ter lido o
acesso compartilhado. Este é o de `tama-hub token`, para scripts; aparelhos
pareados antes desta versão o usam até abrirem o hub de novo, quando ganham o seu.

## Chat

Tocar no título abre as opções da conversa. **Voltar para antes de uma mensagem** desfaz
dela em diante: só a conversa, ou também o código. O hub usa o `/rewind` do Claude Code e confere a tela a cada passo. O texto
volta para o campo.

- No código só voltam as edições feitas pelas ferramentas do Claude, não o que
  comandos mudaram.
- O Claude precisa estar parado, com o campo do terminal vazio.
- O Claude Code só grava a volta na mensagem seguinte. Se ele for encerrado antes,
  o que foi desfeito pode reaparecer.

O que você manda com o Claude ocupado espera na fila. **Enviar agora** faz o Claude ler tudo o
que está nela na hora, como o `Ctrl+X Ctrl+S` do Claude Code (2.1.275 ou mais novo): o que
dá para deixar em segundo plano continua lá, e uma resposta pela metade é interrompida.

**Imagens**, nas opções da conversa, junta todas as dela: as do Claude, as que você mandou e as das
ferramentas. Tocar em uma, ali ou na conversa, abre-a; deslizar passa para a vizinha, e **Ver na
conversa** leva a onde ela apareceu. A pinça ou um toque aumentam a imagem, e um dedo a move. O hub não guarda cópias: a que saiu do PC não aparece mais.

**Em segundo plano** lista os comandos que o Claude deixou rodando, com a saída e o
código de saída. **Parar** encerra os processos daquele comando.

Digitar `/` no começo da mensagem lista as skills e os comandos; tocar em um o escreve
no campo. O que um comando do Claude Code responde, como `/context`, aparece na conversa.
Depois de `/clear`, a conversa continua na lista, vazia, e a mensagem seguinte começa outra
no lugar dela. Os que só abrem um menu não estão na lista: use o Terminal.

O **＋** também põe skills, comandos e mensagens anteriores no campo, pula para uma
mensagem sua e abre alterações, arquivos e servidores.

## Terminal

Embaixo do terminal há uma barra só: as teclas, que deslizam, e no fim o botão ⋮ e o
do teclado. O que se digita aparece no próprio terminal. As teclas são suas: em **⋮ ›
Teclas e gestos** dá para mudar a ordem, tirar e criar outras, que apertam teclas em sequência (`Ctrl+X, Esc, g`) ou escrevem um
texto. Ficam guardados em cada aparelho. As teclas vão para o programa do painel,
não para o tmux: o prefixo dele (`Ctrl+B`) não funciona aqui.

| Gesto | Faz | Botão |
|---|---|---|
| Deslizar um dedo para o lado | Troca de janela; se a tela rola para o lado, só na borda | ⋮ › Janela do tmux |
| Deslizar dois dedos para o lado | Troca de painel | ⋮ › mapa dos painéis |
| Pinça | Muda o tamanho da letra | ⋮ › Tamanho da letra |
| Tocar | Abre o teclado | ícone do teclado |
| Toque duplo | Cola | Colar |
| Toque triplo | Nada, até você escolher | |
| Deslizar dois dedos para baixo | Fecha o teclado | voltar do Android |

Um texto de várias linhas aparece antes de ser colado. Num navegador, cole nessa
janela: sem HTTPS, só o app lê a área de transferência.

O **✕** no fim de cada linha de Terminais fecha aquele terminal, como **Fechar este terminal**
no ⋮ e nas opções da conversa. A pergunta antes diz o que será encerrado.

O **⋮** de cada sessão do tmux abre a lista das janelas dela. Ali dá para abrir uma janela,
renomear a sessão, copiar o link do app e fechar tudo. Tocar numa janela mostra os terminais
dela, que se movem ou fecham um a um, e onde ela se divide, muda de nome ou de lugar.

Em **⋮** ficam:

- **o mapa dos painéis** da janela: um toque leva ao painel;
- **Ajustar o PC a esta tela:** já vem ligado. As linhas cabem aqui, e a janela do PC muda
  de tamanho enquanto o terminal estiver aberto; ela volta uns 5 segundos depois;
- **Atalhos:** comandos prontos do Claude e do tmux, como dividir e dar zoom;
- **Setas flutuantes:** também na tecla de setas da barra; dá para arrastar, recolher e travar;
- **Tela cheia:** só o terminal.

Os gestos se escolhem em **Teclas e gestos**, também em Ajustes.

O hub guarda o desenho do tmux a cada 30 segundos. Se ele fechar, como ao reiniciar o PC,
a lista oferece **Reabrir**: voltam sessões, janelas, painéis e pastas, e cada Claude
retoma a sua conversa. Outros programas não voltam; o painel abre com o shell na mesma
pasta. No PC, `tama-hub restore` faz o mesmo.

Com um teclado físico, as teclas vão direto ao terminal, com Alt como Meta, e a barra
some até o próximo toque. `Ctrl+Shift+1`, `2` e `3` trocam entre Chat, Terminal
e Código; `Ctrl+Shift+K` mostra os abertos.

## Navegação

A lista tem duas abas: **Conversas** e **Terminais**. O que espera por você aparece acima, nas
duas.

**Abertos aqui**, no título da conversa, mostra as conversas e os terminais que você abriu neste aparelho, com uma
prévia ao vivo. Dá para reordenar, fixar no topo da lista e tirar; nada fecha no PC. Ao
abrir de novo, a página volta para onde você estava. Em telas largas, a lista fica ao lado
e, a partir de 1000 px, o código também, junto da conversa ou do terminal. As divisórias se
arrastam, cada aparelho guarda as suas larguras e um toque duplo volta ao original.

**Ajustes** guarda, neste aparelho, tema, mascote (coruja ou gato), tamanho do texto, fontes e como agrupar a lista, e
mostra os atalhos do teclado físico. Em **Terminal** se liga a cópia: o que você copiar no tmux do PC, com um
terminal aberto aqui, vem para a área de transferência do aparelho.

Na lista, **Arquivar** guarda a sessão até o próximo prompt ou pedido. Sessões
paradas há 3 horas vão para as arquivadas sozinhas.

## Código

A aba Código tem quatro visões da pasta da sessão:

- **Alterações sem commit:** diff, comentários por linha, visto e stage (**+** e **−**).
- **Arquivos:** navega por qualquer pasta do PC, abre texto e imagem, envia arquivos
  para ela, baixa (pasta vai como zip) e renomeia. Nada é sobrescrito, e excluir
  fica para o terminal.
- **Commits:** busca nas mensagens e abre o diff.
- **Branches e PRs:** o estado de cada branch e, pelo `gh`, os pull requests abertos
  com os checks. Dali também se cria uma branch em outra pasta (worktree, em
  `<repositório>-<branch>`) já com um Claude aberto.

**Buscar**, **Receber** e **Enviar** são `git fetch`, `git pull --ff-only` e `git push`,
nunca forçado. Se os dois lados divergiram, o git recusa e nada muda.

Um arquivo abre com o código colorido. Imagens, vídeos, áudios e PDFs abrem prontos; PDF
pede o `poppler` no PC. Markdown, SVG e HTML têm **Ver pronto**. Em **Commits**, dá para
abrir os arquivos como eram.

Em **Arquivos**, **⋯ › Excluir** manda para a lixeira do PC (pede o `gio`, do GNOME). A sua
pasta pessoal e as que a contêm são recusadas.

No Chat, um bloco `html` ou `svg` do Claude também tem **Ver pronto**. Ele roda isolado:
não lê a página nem o hub, e não busca nada na rede.

**Quadro**, na lista, mostra as sessões em colunas por estado. No app, a tela fica ligada
enquanto ele está aberto. Em telas largas sem conversa aberta, ele também ocupa o lado vazio.

## Uso, custo e saúde do PC

**Computador** tem quatro partes: uso, saúde, servidores e conexão. **Conexão** faz pelo app
o mesmo diagnóstico do `tama-hub doctor` e diz como corrigir.

**Uso** soma o que as sessões do Claude deste PC gastaram,
por dia, modelo e sessão, em 7 ou 30 dias. Sai das conversas em `~/.claude/projects`,
então conversas apagadas não contam. O valor é o que custaria pela API, com os preços
gravados em `src/usage.rs`; um modelo que não está lá aparece só em tokens.

Os **limites do plano** (5 horas e 7 dias) o Claude Code só conta à barra de status.
Para o hub saber:

```sh
tama-hub limits on    # desfaz com "off"
```

Isso muda o `statusLine` do seu `settings.json`, com backup: o hub recebe os limites e
em seguida roda a sua barra, que continua igual. Eles aparecem depois da próxima
resposta do Claude, e se perdem se o hub reiniciar.

**Saúde do PC** mostra CPU, memória, disco, rede e os processos mais pesados, e só mede
enquanto está aberta. Só no Linux.

## Preview

**Servidores locais do PC**, na tela inicial, lista os servidores web que o seu
usuário está rodando. Tocar em um abre a página dentro do app, com cliques, login e
recarga automática. Os de Docker rodam como outro usuário e não aparecem na lista:
abra pela porta.

- **Comentar:** toque num elemento e escreva; o endereço, o seletor e o seu texto
  vão para a mensagem do Chat da sessão escolhida, sem enviar.
- **Parar:** pede confirmação e encerra o processo no PC (`SIGTERM`).
- **No navegador:** abre a mesma página fora do app.

Quais portas podem ser abertas se decide no PC:

```sh
tama-hub preview                  # mostra
tama-hub preview 3000-3999,5173   # só estas; também "all" (padrão) e "none"
```

Para o servidor, o celular parece um navegador deste PC. A página é servida sem
`X-Frame-Options` e `Content-Security-Policy`, que impediriam de mostrá-la no app.
Só funciona o que é HTTP simples: um servidor local em HTTPS não abre.

## Avisos de scripts

Qualquer script deste PC fala com os seus aparelhos:

```bash
tama-hub notify "backup pronto"                      # --title, --from, --link, --image, --error, --silent
tama-hub show tela.png "Tela nova"                   # prévia na conversa; ver abaixo
tama-hub ask "subir pra produção?" --options sim,nao # espera e imprime a resposta
tama-hub job start build "Compilando"                # tarefa longa: uma linha ao vivo
tama-hub job update build "linkando" --percent 40
tama-hub job end build "3 avisos"                    # vira um aviso; --error se falhou
```

`show` aceita um arquivo, uma porta ou um endereço (`http://localhost:8000/pagina.html`).
Rodado pelo Claude, fica na conversa, com uma prévia, no ponto em que foi mostrado;
fora disso, em **Avisos e tarefas**. O aviso abre direto no que foi
mostrado, e chega sem som se você está usando o PC. Um HTML que carrega outros
arquivos precisa de um servidor local.

Rodado pelo Claude, `ask` pergunta na conversa dele; fora disso, na tela inicial.
`ask` sem `--options` aceita só texto livre. Ele sai com erro, sem imprimir nada,
se você negar, se passar o `--timeout` (`90s`, `10m`, `2h`) ou se o hub cair;
interrompido, a pergunta some do celular. Texto que começa com `--` vai depois de `--`:

```bash
[ "$(tama-hub ask 'rodar a suíte lenta?' --options sim,nao)" = sim ] && cargo test
```

CI e cron de outra máquina da sua tailnet avisam por HTTP. `image` é um arquivo deste
PC ou um endereço, que o hub copia na hora; se a cópia falhar, o aviso vai sem ela:

```bash
curl http://ENDERECO-DO-PC:8263/api/alerts -H "Authorization: Bearer $TAMA_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"text": "Cobertura subiu", "url": "https://ci.example/1", "image": "https://ci.example/1.png"}'
```

O token (`tama-hub token`) também aprova comandos e digita neste PC: só o guarde em
máquinas suas.

**Silenciar este PC**, na página, corta todas as notificações menos os pedidos e
as perguntas, até você voltar a avisar. Vale para todos os aparelhos e continua
depois de reiniciar o hub. O que aconteceu no silêncio fica na página, sem
notificação atrasada.

## Opções

`tama-hub options` mostra e `tama-hub set <opção> <valor>` muda; também em **Opções do
hub**, na página. Ficam em `~/.local/share/tama/hub-options.json` e valem na hora.

| Opção | Padrão | Efeito |
|---|---|---|
| `quiet_when_here` | `on` | não avisa fim de turno enquanto você usa o PC (só no GNOME) |
| `nested_agents` | `off` | avisa também de agentes abertos por outro agente; desligado, eles nascem silenciados |
| `fetch_minutes` | `0` | intervalo do `git fetch` nos projetos com sessão aberta; `0` desliga |

Outros comandos:

- `tama-hub <pasta>` abre a sessão do tmux daquele projeto, ou volta a ela.
- `tama-hub setup <pasta>` põe os hooks só naquele projeto, em `.claude/settings.local.json`.
- `tama-hub skill` ensina o Claude Code a usar `notify`, `ask` e `job`.

Um terminal aberto pelo celular tem `TAMA_CLIENT=phone` no ambiente.

## Quando algo não funciona

`tama-hub doctor` confere os programas, o serviço, os hooks, o Tailscale e os
aparelhos, e diz como corrigir cada problema. Ele não muda nada.

Requer `curl` (os hooks chamam o hub por ele), `tmux` para conversar com as
sessões e, para o celular, o Tailscale. Digitar nas sessões só funciona no Linux.

Testes: `cargo test` e `node --test web/*.test.mjs`.

O visual vem do design system Graticule. Para trazer uma versão nova dele: `node graticule.mjs <pasta do design system>`.

## Quando o hub digita

Um Enter no lugar errado aprova uma permissão ou executa um comando. Por isso:

- só digita se o Claude daquela sessão estiver em primeiro plano no painel;
- uma mensagem só vai com o campo do Claude visível, nunca sobre um menu ou diálogo;
- um rascunho que estava no campo é guardado e volta depois do envio;
- o Enter só sai depois que o texto aparece no campo.

A aba Terminal manda teclas direto, inclusive para diálogos: ali você vê a tela.

## Rede

| Endereço | Rotas | Acesso |
|---|---|---|
| `127.0.0.1:8263` | `/`, `/hook`, `/statusline` e `/api` | só esta máquina; `/hook` e `/statusline`, só o seu usuário |
| `<ip do Tailscale>:8263` | `/`, `/api` e `/download` | aparelhos do seu Tailscale |

Cada preview aberto escuta também em `<ip do Tailscale>:<porta + 20000>`, e só atende
o aparelho que o abriu pelo hub. Tirar o acesso do aparelho corta o preview na hora.

`/api` sempre exige `Authorization: Bearer <token>`: aprovar um comando equivale
a executá-lo neste PC. `/download` só aceita os links temporários que a `/api` cria. O hub não escuta na rede local. Se o Tailscale estiver
parado, ele espera e conecta quando subir. `TAMA_HUB_PORT` muda a porta; use a
mesma no `setup`.

## API

`GET /api/events` é um stream SSE. Cada mensagem traz o estado inteiro, então
reconectar basta para ficar em dia:

```json
{
  "sessions": [{"id": "…", "cwd": "/work/tama", "status": "waiting", "last_prompt": "…", "last_message": null, "has_terminal": true, "updated_at": 1798066967}],
  "requests": [{"id": "57b7…", "session_id": "…", "cwd": "/work/tama", "tool_name": "Bash", "tool_input": {"command": "ls"}, "created_at": 1798066967}],
  "alerts": [{"id": "8e30…", "text": "backup pronto", "title": null, "origin": "cron", "is_error": false, "is_silent": false, "at": 1798066967}],
  "jobs": [{"id": "build", "title": "Compilando", "text": "linkando", "percent": 40, "started_at": 1798066967}],
  "is_quiet": false
}
```

`status` é `working`, `waiting`, `done`, `failed` ou `idle` (você parou o turno).
Sem `has_terminal`, a sessão é só leitura. A pergunta de um script é um pedido com
`session_id` vazio e o nome do script em `cwd`.

`GET /api/notices` também é SSE, mas só fala quando há algo para notificar:
`requests`, como acima, `finished`, os turnos que terminaram sozinhos, e
`working`, os turnos em andamento. `suggestion`, nas sessões e em `finished`, é o
próximo prompt que o Claude sugere, lido da tela; aparece alguns segundos depois do fim. Um turno que termina com você no PC (teclado ou
mouse no último minuto; só no GNOME) não entra em `finished`. De uma sessão
silenciada só vêm os pedidos; com o PC silenciado, também. `alerts` e `jobs` são
os dos scripts; cada tarefa muda aqui no máximo a cada 10 s, para poupar bateria.

`POST /api/requests/{id}` responde um pedido:

```json
{"decision": "allow"}
{"decision": "allow", "mode": "acceptEdits"}
{"decision": "deny", "message": "use pnpm"}
{"decision": "answer", "answers": {"Qual banco?": "Postgres"}}
```

`mode` vale só para planos: `default` (padrão) ou `acceptEdits`. `answer` vale só para `AskUserQuestion`: a chave é o texto da pergunta e o valor
pode ser livre. Devolve `204`; `410` se já foi respondido; `422` se a resposta
não serve para o pedido.

Rotas de uma sessão, em `/api/sessions/{id}`:

| Rota | Faz |
|---|---|
| `GET /chat?after=<next>` | SSE da conversa: `entries` novas e, em `writing`, o texto que o Claude está escrevendo. `next` diz de onde continuar. Sem `after`, o final dela |
| `GET /image?at=&index=` | imagem de uma entrada `image` da conversa, em base64 |
| `GET /pictures` | as entradas da conversa inteira que podem ter imagens, e em `from` a posição do pedido de onde cada uma veio |
| `GET /agents` | subagentes da sessão, do mais recente ao mais antigo; `/agents/{id}/chat` e `/agents/{id}/image` são como os da sessão |
| `POST /message` `{"text": "…"}` | envia uma mensagem |
| `POST /stop` | para o turno |
| `POST /send-now` | faz o Claude ler já o que está na fila |
| `GET /screen?cols=50&rows=30` | SSE da tela do painel: só as linhas que mudaram, com os códigos de cor. Com `cols` e `rows`, a janela do tmux fica desse tamanho enquanto a conexão durar, e volta 5 s depois |
| `GET /history?from=<linha>` | até 2.000 linhas que já saíram da tela |
| `POST /archive` `{"is_archived": true}` | guarda a sessão até algo novo, e tira o aviso de turno terminado |
| `POST /mute` `{"is_muted": true}` | silencia a sessão, menos os pedidos |
| `POST /keys` `{"text": "…"}` ou `{"key": "C-M-S-Up"}` | digita direto no terminal; as teclas têm os nomes do tmux. `{"paste": "…"}` cola, com quebras de linha |

Rotas dos scripts:

| Rota | Faz |
|---|---|
| `POST /api/alerts` `{"text": "…"}` | avisa; aceita `title`, `origin`, `url`, `image`, `is_error` e `is_silent`. `422` com `bad_link` ou `no_image` |
| `POST /api/shows` `{"show": "/caminho/tela.png", "text": "Tela nova"}` | avisa e mostra um arquivo ou `http://localhost:…`; aceita `tmux` e `pane`. `422` com `no_file`, `no_server`, `port_not_allowed` ou `bad_link` |
| `POST /api/alerts/{id}/dismiss` e `/api/alerts/dismiss` | dispensa um aviso; dispensa todos |
| `POST /api/asks` `{"text": "…", "options": []}` | responde `{"answer": "…"}` só quando você responder; `null` se negou |
| `POST /api/jobs` `{"id": "build", "percent": 40}` | começa ou atualiza uma tarefa; aceita `title`, `text` e `is_start` |
| `POST /api/jobs/end` `{"id": "build"}` | termina; aceita `text` e `is_error` |
| `POST /api/quiet` `{"is_quiet": true}` | silencia este PC, menos os pedidos |

Rotas do seu tmux (o servidor padrão):

| Rota | Faz |
|---|---|
| `POST /api/sessions/{id}/rewind` `{"prompt": "…", "nth": 1, "restores_code": false}` | volta para antes do prompt; `nth` conta do fim, entre os de mesmo texto. `422` com `no_prompt` ou `no_code` |
| `GET /api/sessions/{id}/shells` | comandos em segundo plano; `/{shell}` traz os últimos 64 KB da saída |
| `POST /api/sessions/{id}/shells/{shell}/stop` | encerra o comando |
| `GET /api/skills?dir=` | skills e comandos seus, do projeto e dos plugins |
| `GET /api/prompts?dir=&text=` | o que você já digitou no projeto, do mais novo ao mais velho |
| `GET /api/files/pdf?path&page` | uma página de um PDF, em PNG |
| `GET /api/git/tree` e `/api/git/file` `?dir&hash&path` | pasta e arquivo como eram num commit |
| `POST /api/files/trash` `{"path": "/a/b"}` | manda para a lixeira do PC |
| `GET /api/saved-tmux` | o tmux que fechou e pode ser reaberto, ou `null`; `POST` em `/restore` reabre e em `/forget` dispensa |
| `GET /api/panes` | SSE com todos os painéis; `claude` é a sessão que roda em cada um |
| `POST /api/panes` `{"cwd": "~/projeto", "program": "claude"}` | abre uma janela; `program` é `claude`, `continue` ou `shell`; `session`, se vier, é a sessão do tmux, criada se não existir |
| `/api/panes/{id}/` com `screen`, `history` ou `keys` | como nas sessões, em qualquer painel |
| `POST /api/panes/{id}/arrange` `{"change": "split"}` | reorganiza em torno do painel: `rename_window` e `rename_session` (com `name`), `swap_window` (`with`, outro painel), `join` (`to`, outro painel), `break`, `split`, `split_beside`, `new_window`, `zoom`, `close_window` e `close_session` |
| `GET /api/panes/{id}/peek` | as últimas linhas escritas, sem cores |
| `GET /api/clipboard` | SSE com o que for copiado no tmux a partir de agora |
| `POST /api/panes/{id}/close` | fecha o painel e encerra o que roda nele |
| `GET /api/devices` | aparelhos com acesso |
| `POST /api/devices` `{"name": "…"}` | troca um código, ou o acesso compartilhado, por um token próprio |
| `POST /api/devices/{id}/revoke` | tira o acesso; `shared` troca o compartilhado |
| `POST /api/devices/{id}/notices` `{"is_on": false}` | desliga ou liga os avisos de um aparelho |
| `POST /api/pairings` | novo código de pareamento: `code`, `link` com o endereço do Tailscale e `qr`, em SVG; os dois são `null` sem Tailscale |
| `GET /api/projects` | pastas onde você já usou o Claude |
| `GET /api/git/changes?dir=<pasta>` | branch e arquivos alterados do repositório que contém a pasta |
| `GET /api/git/diff?dir=&path=&area=` | diff de um arquivo; `area` é `staged`, `unstaged` ou `untracked` |
| `POST /api/git/stage` `{"dir": "…", "path": "…", "is_staged": true}` | põe o arquivo no stage ou tira |
| `GET /api/git/commits?dir=&text=&skip=` | 50 commits por vez; `text` busca nas mensagens |
| `GET /api/git/commit?dir=&hash=` | o diff de um commit |
| `GET /api/git/branches?dir=` | branches locais, com o remoto e a pasta de cada uma |
| `GET /api/git/pulls?dir=` | pull requests abertos, com a conta dos checks; precisa do `gh` autenticado |
| `POST /api/git/sync` `{"dir": "…", "action": "fetch"}` | `fetch`, `pull` (só avanço) ou `push` |
| `POST /api/git/worktrees` `{"dir": "…", "branch": "feat/x"}` | abre a branch numa pasta ao lado e devolve `path` |
| `GET /api/folders?path=` | o que há numa pasta |
| `POST /api/folders/files?path=&name=` | grava o corpo como arquivo novo, de qualquer tamanho |
| `POST /api/files/rename` `{"path": "…", "name": "…"}` | renomeia, sem sobrescrever |
| `GET /api/usage?days=7&offset_secs=-10800` | gasto por dia e modelo, e as 15 sessões mais caras; até 30 dias, que viram à meia-noite de quem pede |
| `GET /api/limits` | `five_hour` e `seven_day`, com `used_percentage` e `resets_at`; `null` se desconhecidos |
| `GET` e `POST /api/options` `{"name": "fetch_minutes", "value": 15}` | mostra e muda as opções |
| `GET /api/health` | CPU, memória, disco, rede e processos, medidos na hora |
| `GET /api/servers` | servidores web do seu usuário, e `ports`, as portas permitidas |
| `POST /api/servers/stop` `{"port": 5173, "pid": 123}` | encerra o processo, se ainda for ele naquela porta |
| `POST /api/previews` `{"port": 5173}` | aceita `path`; devolve `url`, um link que abre o servidor uma vez, por 2 min; `422` com `no_server` ou `port_not_allowed` |
| `GET` e `POST /api/preview-ports` `{"ports": "3000-3999"}` | mostra e muda as portas permitidas |
| `POST /api/downloads` `{"path": "…"}` | devolve `url`, um link que baixa o arquivo, ou a pasta em zip, sem token por 5 min |
| `GET /api/files?dir=&path=` | texto (até 512 KB) ou imagem de um arquivo do PC; se `path` não existe em `dir`, procura no repositório o único arquivo que termina assim |
| `POST /api/uploads?name=foto.png` | guarda o corpo (até 30 MB) em `~/.cache/tama-hub/uploads` e devolve `path`, que vai na mensagem como `@path`. Apagado depois de uma semana, quando o hub inicia |

Aqui o hub digita em qualquer programa, inclusive no shell: quem tem o token roda
comandos no PC.

Quando não é seguro ou possível digitar, devolvem `409` com o motivo em `error`:
`waiting`, `dialog`, `gone`, `no_terminal`, `not_working`, `still_working`, `draft` ou
`unconfirmed` (digitou, mas não viu o resultado; confira antes de repetir).

## Limites conhecidos

- Um comando aprovado no terminal continua na lista até terminar de rodar: o
  Claude Code não avisa no momento da aprovação.
- A sessão aparece no primeiro prompt, não ao abrir o Claude.
- O estado fica em memória. Reiniciar o hub devolve os pedidos abertos ao
  terminal, as sessões reaparecem no próximo evento, e as silenciadas voltam a avisar. Avisos e tarefas
  de scripts também se perdem, e uma pergunta aberta (`ask`) falha.
- Ficam os 50 últimos avisos, por 24 h. Uma tarefa sem notícia há 12 h some.
- Uma sessão morta sem encerrar some em até 1 min, ou em 12h se estava fora do tmux.
- O chat mostra as últimas 300 entradas da conversa.
- O hub reconhece o campo do Claude pelo desenho da tela. Se uma versão nova
  mudar esse desenho, o envio é recusado, e a aba Terminal continua funcionando.
