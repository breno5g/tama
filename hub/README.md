# tama-hub

A central dos agentes: roda no PC, acompanha todas as sessões do Claude Code e
deixa responder permissões, perguntas e planos de fora do terminal. Nas sessões
dentro do tmux, também dá para ler a conversa, mandar mensagem, parar o turno e
usar o terminal. Enquanto o app Android não existe, o cliente é uma página que o
próprio hub serve.

O diálogo continua aparecendo no terminal: vale quem responder primeiro. Sem
resposta, ou com o hub desligado, o Claude Code segue como se ele não existisse.
Nada é aprovado sozinho.

## Rodando

```bash
cargo install --path .        # instala o tama-hub em ~/.cargo/bin
tama-hub setup                # adiciona os hooks ao settings.json do Claude Code (com backup)
tama-hub service install      # roda em segundo plano e sobe com o sistema (systemd)
tama-hub pair                 # QR code que abre a página no celular, já autorizada
```

Sem o serviço, `tama-hub` roda no terminal. Depois de atualizar o código, repita
os três primeiros comandos: o `setup` troca os hooks antigos e o `service install`
reinicia o hub. Sessões já abertas só enxergam os hooks novos depois de reiniciadas.

Para desfazer: `tama-hub uninstall` tira só os nossos hooks e
`tama-hub service uninstall` para o serviço.

O QR code contém o token. Quem o tiver, dentro do seu Tailscale, pode aprovar
comandos **e digitar nas suas sessões**, o que equivale a usar este PC.

Requer `curl` (os hooks chamam o hub por ele), `tmux` para conversar com as
sessões e, para o celular, o Tailscale. Digitar nas sessões só funciona no Linux.

Testes: `cargo test` e `node --test web/markdown.test.mjs`.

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
| `127.0.0.1:8263` | `/`, `/hook` e `/api` | só esta máquina |
| `<ip do Tailscale>:8263` | `/` e `/api` | aparelhos do seu Tailscale |

`/api` sempre exige `Authorization: Bearer <token>`: aprovar um comando equivale
a executá-lo neste PC. O hub não escuta na rede local. Se o Tailscale estiver
parado, ele espera e conecta quando subir. `TAMA_HUB_PORT` muda a porta; use a
mesma no `setup`.

## API

`GET /api/events` é um stream SSE. Cada mensagem traz o estado inteiro, então
reconectar basta para ficar em dia:

```json
{
  "sessions": [{"id": "…", "cwd": "/work/tama", "status": "waiting", "last_prompt": "…", "last_message": null, "has_terminal": true, "updated_at": 1798066967}],
  "requests": [{"id": "57b7…", "session_id": "…", "tool_name": "Bash", "tool_input": {"command": "ls"}, "created_at": 1798066967}]
}
```

`status` é `working`, `waiting`, `done`, `failed` ou `idle` (você parou o turno).
Sem `has_terminal`, a sessão é só leitura.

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
| `GET /chat?after=<next>` | conversa em `entries`; `next` diz de onde continuar. Sem `after`, o final dela |
| `POST /message` `{"text": "…"}` | envia uma mensagem |
| `POST /stop` | para o turno |
| `GET /screen` | a tela do painel, em texto |
| `POST /keys` `{"text": "…"}` ou `{"key": "Escape"}` | digita direto no terminal |

Quando não é seguro ou possível digitar, devolvem `409` com o motivo em `error`:
`waiting`, `dialog`, `gone`, `no_terminal`, `not_working`, `still_working` ou
`unconfirmed` (digitou, mas não viu o resultado; confira antes de repetir).

## Limites conhecidos

- Um comando aprovado no terminal continua na lista até terminar de rodar: o
  Claude Code não avisa no momento da aprovação.
- A sessão aparece no primeiro prompt, não ao abrir o Claude.
- O estado fica em memória. Reiniciar o hub devolve os pedidos abertos ao
  terminal, e as sessões reaparecem no próximo evento.
- Uma sessão morta sem encerrar some depois de 12h.
- O chat mostra as últimas 300 entradas da conversa, e ainda exibe prompts
  desfeitos com `/rewind`.
- O hub reconhece o campo do Claude pelo desenho da tela. Se uma versão nova
  mudar esse desenho, o envio é recusado, e a aba Terminal continua funcionando.
