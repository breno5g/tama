# tama

Acompanhe e responda ao Claude Code de longe do computador. E tenha um bichinho
no terminal.

O tama tem três partes:

| Parte | O que é | Documentação |
|---|---|---|
| **Hub** | Roda no PC, acompanha as sessões do Claude Code e serve a página que você abre no celular ou no tablet | [hub/README.md](hub/README.md) |
| **App Android** | Abre a página do hub e traz notificações que se respondem ali mesmo, voz, câmera e widget | [android/README.md](android/README.md) |
| **Terminal** | O tamagotchi que deu origem ao projeto: um pet que também fala, pergunta e mostra progresso para os seus scripts | [docs/terminal.md](docs/terminal.md) |

O app precisa do hub. O pet do terminal funciona sozinho.

## O que dá para fazer do celular

- **Responder** a permissões, perguntas e planos, pela notificação ou pela página.
  O diálogo continua no terminal, e vale quem responder primeiro.
- **Conversar** com as sessões abertas no tmux: mandar mensagens, fotos e arquivos,
  ditar, parar o turno ou voltar para antes de uma mensagem.
- **Usar o terminal**, com teclas e gestos próprios, e organizar janelas e painéis do tmux.
- **Ver o código**: diffs, arquivos, commits, branches e pull requests.
- **Abrir servidores locais** do PC e comentar nos elementos da página.
- **Acompanhar** o uso, o custo, os limites do plano e a saúde do PC.
- **Receber avisos dos seus scripts**, com `tama-hub notify`, `ask`, `show` e `job`.

## Começando

### Hub e app

No PC, você precisa de Linux, [Rust](https://rustup.rs), `tmux`, `curl` e
[Tailscale](https://tailscale.com). No aparelho, de Android 12 ou mais novo e do
Tailscale na mesma conta.

```bash
git clone https://github.com/breno5g/tama && cd tama
cargo install --path hub      # instala o tama-hub
tama-hub setup                # adiciona os hooks ao Claude Code, com backup
tama-hub service install      # roda em segundo plano e sobe com o sistema
tama-hub pair                 # mostra o QR code que abre a página no aparelho
```

Para ter notificações, instale o `.apk` da
[última release](https://github.com/breno5g/tama/releases/latest). Depois, abra a página
no navegador do aparelho e toque em **Usar no app tama, com notificações**.

Reinicie as sessões do Claude Code que já estavam abertas: só as novas têm os hooks. Se
algo não funcionar, `tama-hub doctor` diz o que corrigir.

> Um aparelho pareado aprova comandos e digita nas suas sessões, o que equivale a usar o
> seu PC. A conversa vai direto de um ao outro pelo Tailscale, e o hub não escuta na rede
> local. Se perder o aparelho, rode `tama-hub revoke all`.

### Pet no terminal

```bash
cargo install --path .
tama                                               # escolha a espécie e o nome
tama say "deploy concluído!" --type success        # em outro terminal
tama ask "subir pra produção?" --options sim,nao   # espera e imprime a resposta
```

São 11 espécies, em português e inglês. O pet também recebe mensagens por HTTP e
roda no Termux.

## Desenvolvendo

| Pasta | Conteúdo | Testes |
|---|---|---|
| `src/` | pet do terminal, em Rust | `cargo test` |
| `hub/src/` | hub, em Rust | `cd hub && cargo test` |
| `hub/web/` | página do hub, em JavaScript sem build | `node --test hub/web/` |
| `android/` | app, em Kotlin | `cd android && ./gradlew testDebugUnitTest lintDebug` |
| `scripts/` | hooks do Claude Code para o pet e instalação no Termux | |
| `design/` | protótipos das telas | |

A action de testes roda tudo isso a cada push. O visual do hub e do app segue o
[DESIGN.md](DESIGN.md), e o [docs/PARITY.md](docs/PARITY.md) lista os recursos feitos e
os que ficaram de fora.

Uma tag `v*` publica o APK em
[Releases](https://github.com/breno5g/tama/releases). O passo a passo está em
[Lançando uma versão](android/README.md#lançando-uma-versão).
