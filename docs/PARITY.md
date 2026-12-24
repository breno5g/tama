# Paridade com o Moshi

O que a V2 do tama precisa ter para fazer tudo o que o [Moshi](https://getmoshi.app)
faz. Primeiro reproduzimos; depois adaptamos ao nosso fluxo.

Levantado em 2026-12-23 a partir da documentação pública, não do app em uso.
O Moshi é fechado: reproduzimos o comportamento, não código, textos ou marca.

**Estado:** ✅ pronto · 🟡 parcial · ⬜ falta · ➖ fora do seu uso atual.
**Etapa:** ordem sugerida, explicada em [Etapas](#etapas).
Os IDs são fixos: use-os em commits e conversas ("CHAT-07"). Ao concluir um item,
mude só o estado. "Hub" é o `hub/`; "V1" é o app de terminal, que continua como está.

## Resumo

| Área | ✅ | 🟡 | ⬜ | ➖ | Total |
|---|---|---|---|---|---|
| 1. Conexão e rede | 4 | 0 | 0 | 13 | 17 |
| 2. Terminal | 15 | 1 | 0 | 2 | 18 |
| 3. tmux e outros multiplexadores | 9 | 0 | 0 | 5 | 14 |
| 4. Barra lateral | 9 | 0 | 0 | 2 | 11 |
| 5. Chat | 24 | 0 | 0 | 0 | 24 |
| 6. Central de agentes | 14 | 1 | 0 | 0 | 15 |
| 7. Notificações | 13 | 0 | 0 | 0 | 13 |
| 8. Código | 10 | 0 | 0 | 1 | 11 |
| 9. Anexos e voz | 7 | 0 | 0 | 2 | 9 |
| 10. Preview | 5 | 0 | 0 | 3 | 8 |
| 11. Gestos e runas | 2 | 0 | 0 | 3 | 5 |
| 12. Chief | 0 | 0 | 0 | 9 | 9 |
| 13. Outros agentes | 2 | 0 | 0 | 3 | 5 |
| 14. Hub no PC | 9 | 0 | 0 | 3 | 12 |
| 15. Segurança | 6 | 0 | 0 | 2 | 8 |
| 16. App e aparência | 4 | 0 | 0 | 6 | 10 |
| 17. Recursos do iPhone | 1 | 1 | 0 | 3 | 5 |
| **Total** | **134** | **3** | **0** | **57** | **194** |

## 1. Conexão e rede

Fontes: [conexões](https://getmoshi.app/docs/connections), [redes](https://getmoshi.app/docs/networks), [Tailscale](https://getmoshi.app/docs/tailscale), [Tailcat](https://getmoshi.app/docs/tailcat), [Osewa](https://getmoshi.app/docs/osewa), [sessões](https://getmoshi.app/docs/terminal-sessions)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| NET-01 | Acesso sem IP público | O celular alcança o PC de qualquer rede | ✅ Tailscale (app do sistema) | 1 |
| NET-02 | Pareamento por QR | Ler um QR no PC basta para conectar | ✅ `tama-hub pair` | 1 |
| NET-03 | Reconexão automática | Volta sozinho depois de sono ou troca de rede, com o estado em dia | ✅ a página e os avisos voltam sozinhos | 3 |
| NET-04 | Vários PCs | Salvar, editar, duplicar, reordenar e excluir; nome e ícone por PC | ➖ só há um PC em uso | 5 |
| NET-05 | Estado de cada PC | Conectado, desatualizado, parado ou inacessível, com a correção sugerida | ➖ só há um PC em uso | 5 |
| NET-06 | Rotas por PC | Vários endereços para o mesmo PC; tenta a rede local, depois as outras | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-07 | Conexão SSH | Abrir um host só com SSH, sem o hub: senha ou chave, porta, usuário | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-08 | Verificação da chave do host | Mostra a impressão digital na primeira vez e bloqueia se ela mudar | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-09 | Jump host | SSH passando por um bastião | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-10 | Encaminhar agente SSH | O host assina com a chave do celular, com aprovação automática, por sessão ou sempre | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-11 | Mosh | Terminal por UDP que sobrevive à troca de rede; faixa de portas e caminho configuráveis | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-12 | Eternal Terminal | O mesmo por TCP | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-13 | Escolha do transporte | Automático por padrão, com opção de usar outro só daquela vez | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-14 | Osewa (QUIC com TLS de reserva) | Sessão persistente com histórico no host | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-15 | Tailscale/Headscale embutido | Entra na rede sem VPN no aparelho | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-16 | Túnel sem conta (Tailcat) | Alcança um PC pareado sem Tailscale nem porta aberta | ➖ o hub e o Tailscale já ligam os dois | 6 |
| NET-17 | Manter vivo em segundo plano | Segura a conexão ao trocar de app e reabre o último terminal | ✅ | 3 |

## 2. Terminal

Fontes: [sessões](https://getmoshi.app/docs/terminal-sessions), [rolagem](https://getmoshi.app/docs/scrolling), [clipboard](https://getmoshi.app/docs/clipboard), [teclado](https://getmoshi.app/docs/keyboard), [CJK](https://getmoshi.app/docs/cjk-input)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| TERM-01 | Terminal completo | Roda TUIs (Claude, vim, htop) com cor, cursor e redimensionamento | ✅ | 3 |
| TERM-02 | Digitação direta | O que se digita no celular chega ao painel na hora | ✅ | 2 |
| TERM-03 | Vários terminais abertos | Minimizar, voltar, reordenar, fechar um ou todos; prévia ao vivo | ✅ em Abertos | 3 |
| TERM-04 | Rolagem | Arrastar rola o histórico do tmux; saída nova não tira você do lugar | ✅ no shell; programas em tela cheia rolam com PgUp e PgDn | 3 |
| TERM-05 | Barra de teclas | Ctrl, Esc, Tab, direcional, colar e histórico; botões configuráveis | ✅ | 2 |
| TERM-06 | Modificadores | Ctrl, Alt, Shift armados para a próxima tecla ou travados | ✅ | 3 |
| TERM-07 | Direcional flutuante | Setas com cantos configuráveis (Backspace, Ctrl+C); mover, recolher, travar | ✅ | 4 |
| TERM-08 | Atalhos próprios | Sequências (`C-b, T`) e textos prontos, com Enter opcional | ✅ só teclas do programa, não o prefixo do tmux | 4 |
| TERM-09 | Painel de atalhos | Abas por multiplexador e por agente | ✅ Claude e tmux | 4 |
| TERM-10 | Teclado físico | Atalhos do app, Alt como Meta, barra some sozinha | ✅ | 5 |
| TERM-11 | Selecionar e copiar | Toque longo, alças, abrir e copiar link | ✅ | 3 |
| TERM-12 | Comentar seleção | O trecho vira citação na próxima mensagem | ✅ | 4 |
| TERM-13 | Clipboard remoto (OSC 52) | Copiar no PC cai no clipboard do celular | ✅ pelo buffer do tmux; ligar em Aparência e lista | 4 |
| TERM-14 | Modo zen | Só o terminal; botões num anel ao tocar e segurar | 🟡 tela cheia; no lugar do anel, as Setas flutuantes | 6 |
| TERM-15 | Mouse por toque | Arrastar e clique direito chegam ao programa, com lupa | ➖ fora do uso atual | 6 |
| TERM-16 | Campo de composição | Escrever e revisar antes de enviar; Enter opcional; correção automática configurável | ✅ | 2 |
| TERM-17 | Teclados CJK (IME) | Composição funciona no terminal e no campo de texto | ➖ fora do uso atual | 6 |
| TERM-18 | Variável de ambiente do cliente | O shell sabe que foi aberto pelo app | ✅ `TAMA_CLIENT=phone` | 6 |

## 3. tmux e outros multiplexadores

Fontes: [matriz](https://getmoshi.app/docs/multiplexer), [tmux](https://getmoshi.app/docs/tmux), [Zellij](https://getmoshi.app/docs/zellij), [Herdr](https://getmoshi.app/docs/herdr), [Rex](https://getmoshi.app/docs/rex), [migração](https://getmoshi.app/docs/multiplexer-migrate)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| MUX-01 | Ligar sessão do Claude ao painel | O hub sabe em qual painel do tmux cada sessão está | ✅ | 2 |
| MUX-02 | Lista de sessões do tmux | Janelas, última atividade e se está em uso | ✅ | 3 |
| MUX-03 | Trocar janela, painel e sessão | Por toque e por gesto | ✅ | 3 |
| MUX-04 | Criar, renomear, mover e fechar | Janela, painel e sessão, com confirmação ao fechar | ✅ | 4 |
| MUX-05 | Voltar à mesma sessão | Ao reabrir o app, entra na sessão do tmux de antes | ✅ | 3 |
| MUX-06 | Zoom no painel e miniatura | Pinça foca um painel; mapa mostra a divisão | ✅ | 4 |
| MUX-07 | Opções do tmux | Aplicar título, mouse e barra ao conectar; prefixo configurável; sockets extras | ➖ seu tmux.conf já cuida disso | 5 |
| MUX-08 | Lançador de projeto | `tama-hub <pasta>` abre ou retoma o tmux do projeto | ✅ `tama-hub <pasta>` | 4 |
| MUX-09 | Links diretos | Abrir sessão, janela ou painel por URL (`tama://`) | ✅ `tama://open/…` | 5 |
| MUX-10 | Salvar e restaurar | Layout e conversas voltam depois de reiniciar o PC | ✅ layout, pastas e conversas do Claude; outros programas não | 6 |
| MUX-11 | Zellij | Detectar, listar, trocar abas, aprovar | ➖ você usa tmux | 6 |
| MUX-12 | Herdr e Herdr Core | Idem, com o estado dos agentes | ➖ você usa tmux | 6 |
| MUX-13 | Rex | Idem | ➖ você usa tmux | 6 |
| MUX-14 | Migrar entre multiplexadores | Leva layout e conversas, com prévia do plano | ➖ você usa tmux | 6 |

## 4. Barra lateral

Fonte: [sidebar](https://getmoshi.app/docs/sidebar)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| SIDE-01 | Mapa do PC | Sessões, janelas, painéis e agentes numa árvore ao vivo; tocar leva até lá | ✅ | 3 |
| SIDE-02 | Visão por agente | Agrupada em esperando, terminou, trabalhando e parado | ✅ | 3 |
| SIDE-03 | Busca | Filtra por projeto, painel ou conversa; quem espera vem antes | ✅ | 4 |
| SIDE-04 | Fixar favoritos | Ficam no topo e avisam quando sumiram | ✅ | 5 |
| SIDE-05 | Iniciar agente | Escolher o agente e abrir em aba nova ou painel vazio | ✅ Claude ou terminal, em janela nova; ou divide em Atalhos e inicia ali | 4 |
| SIDE-06 | Passar o trabalho (hand off) | Entregar a conversa a outro agente: assumir ou dar segunda opinião | ➖ você usa o Claude Code | 6 |
| SIDE-07 | Worktree | Criar branch em worktree e abrir como espaço novo | ✅ | 5 |
| SIDE-08 | Git rápido | Pull, push, fetch e copiar o nome da branch | ✅ | 5 |
| SIDE-09 | Vários PCs lado a lado | Trocar de PC sem perder a sessão atual | ➖ só há um PC em uso | 5 |
| SIDE-10 | Tela larga | Em tablet, a barra vira coluna fixa | ✅ | 5 |
| SIDE-11 | Opções da lista | Ordenar, achatar painéis, mostrar modelo e contexto | ✅ | 5 |

## 5. Chat

Fontes: [Chat View](https://getmoshi.app/docs/chat-view), [Claude Code](https://getmoshi.app/docs/chat-view-claude-code), [visuais](https://getmoshi.app/docs/inline-visuals)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| CHAT-01 | Conversa ao vivo | Mostra a sessão aberta no PC, lida do histórico local; terminal e chat são a mesma sessão | ✅ | 2 |
| CHAT-02 | Mandar mensagem | Chega à mesma sessão pelo tmux, com confirmação | ✅ | 2 |
| CHAT-03 | Segurar durante pergunta | Com um diálogo aberto, a mensagem não cai no formulário | ✅ | 2 |
| CHAT-04 | Parar o turno | Interrompe como o Esc e avisa se não parou | ✅ | 2 |
| CHAT-05 | Alternar chat e terminal | Um toque, a qualquer momento | ✅ | 2 |
| CHAT-06 | Markdown | Títulos, listas, código e tabelas que rolam para o lado | ✅ | 2 |
| CHAT-07 | Cartões de ferramenta | Comando e saída, leituras e falhas, agrupados e expansíveis | ✅ | 2 |
| CHAT-08 | Mini diff nas edições | Edit e Write mostram o que mudou | ✅ | 3 |
| CHAT-09 | Lista de tarefas | O estado da lista a cada mudança | ✅ quando o Claude usa a lista | 3 |
| CHAT-10 | Raciocínio | Recolhido, com opção de abrir sempre | ✅ | 3 |
| CHAT-11 | Nível de detalhe | Mostrar tudo, esconder o que deu certo, esconder tudo ou só respostas finais | ✅ | 4 |
| CHAT-12 | Status do turno | "Trabalhando", duração, resumo, interrompido e compactado | ✅ | 2 |
| CHAT-13 | Seguir o fim | Acompanha a mensagem nova; ao subir, aparece um botão para voltar | ✅ | 2 |
| CHAT-14 | Mapa dos prompts | Trilha lateral para pular entre suas mensagens | ✅ | 5 |
| CHAT-15 | Imagens | As do prompt, das ferramentas e do Markdown, com zoom | ✅ no Markdown, as do PC; as da web viram link | 4 |
| CHAT-16 | Subagentes | Lista com estado e a conversa de cada um, só leitura | ✅ | 4 |
| CHAT-17 | Shells em segundo plano | Ver a saída, o código de saída e parar | ✅ | 5 |
| CHAT-18 | Voltar no tempo (rewind) | Só a conversa ou também o código, a partir de um prompt | ✅ | 5 |
| CHAT-19 | Comentar trecho | Sim, Não, Explique, Não sei ou texto próprio | ✅ | 4 |
| CHAT-20 | Abrir arquivo citado | Tocar num arquivo ou link abre a visualização | ✅ | 4 |
| CHAT-21 | Visuais na resposta | Gráfico ou diagrama em HTML, isolado e sem rede | ✅ blocos `html` e `svg` | 6 |
| CHAT-22 | Modelo e contexto no cabeçalho | Nome do modelo e quanto resta de contexto | ✅ | 3 |
| CHAT-23 | Atalhos do campo | Skills, histórico, alterações, arquivos e preview | ✅ | 4 |
| CHAT-24 | Sugestão do Claude | O próximo prompt sugerido no terminal aparece no chat e no aviso; tocar preenche o campo (não é do Moshi) | ✅ | 3 |

## 6. Central de agentes

Fonte: [Agents & Usages](https://getmoshi.app/docs/agents-usages)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| AGENT-01 | Aprovar e negar | Pedido com o comando completo; vale quem responder primeiro | ✅ | 1 |
| AGENT-02 | Responder perguntas | Uma ou várias escolhas e texto livre | ✅ | 1 |
| AGENT-03 | Aprovar plano | Plano em Markdown, com as opções do próprio Claude | ✅ | 2 |
| AGENT-04 | Lista por estado | Precisa de você, trabalhando, terminou, parado | ✅ | 2 |
| AGENT-05 | Uma linha por sessão | Evento novo atualiza a linha em vez de empilhar | ✅ | 1 |
| AGENT-06 | Limpar o pedido em todo lugar | Respondido num aparelho, some dos outros | ✅ ¹ | 1 |
| AGENT-07 | Arquivar | Automático depois de um tempo, ou deslizando | ✅ depois de 3 h, ou por botão | 4 |
| AGENT-08 | Busca, filtros e agrupamento | Por agente, PC e projeto | ✅ busca, estado e projeto; só há um agente e um PC | 4 |
| AGENT-09 | Resposta rápida | Mandar mensagem pela lista, sem abrir a sessão | ✅ | 3 |
| AGENT-10 | Quadro em tela cheia | Uma coluna por estado, tela sempre ligada | ✅ tela ligada só no app | 5 |
| AGENT-11 | Contexto restante | Anel por sessão, com alerta quando está acabando | ✅ em porcentagem | 3 |
| AGENT-12 | Limites de uso | Janelas de 5h e 7d, por modelo, com ritmo e horário de renovação | 🟡 falta a semana por modelo, que o Claude Code não informa | 5 |
| AGENT-13 | Custo estimado | Por dia e modelo, 7 ou 30 dias, em dólar ou tokens | ✅ | 5 |
| AGENT-14 | Saúde do PC | CPU, memória, rede, disco e processos ao vivo | ✅ | 5 |
| AGENT-15 | Fechar agente | Com confirmação | ✅ | 4 |

¹ Um comando aprovado no terminal só some quando termina de rodar: o Claude Code não avisa antes.

## 7. Notificações

Fontes: [notificações](https://getmoshi.app/docs/notifications), [Live Activity](https://getmoshi.app/docs/live-activity), [hooks](https://getmoshi.app/docs/hooks)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| PUSH-01 | Aviso com o app fechado | Pedido, erro e fim de turno chegam ao celular | ✅ | 3 |
| PUSH-02 | Permitir e negar no aviso | Sem abrir o app | ✅ | 3 |
| PUSH-03 | Responder no aviso | Digitar o próximo prompt na própria notificação | ✅ | 3 |
| PUSH-04 | Aviso fixo ao vivo | Turno em andamento na tela de bloqueio; atualiza e some no fim | ✅ | 4 |
| PUSH-05 | Silenciar agente ou PC | Pedidos de permissão continuam avisando | ✅ | 4 |
| PUSH-06 | Comportamento com o app aberto | Alerta, discreto ou desligado | ✅ | 4 |
| PUSH-07 | Quieto enquanto uso o PC | Silencia avisos com a sessão do PC desbloqueada | ✅ só no GNOME, e só para fim de turno | 4 |
| PUSH-08 | Destino do toque | Abrir detalhes, sessão ou decidir pelo tipo | ✅ conversa ou item da lista | 4 |
| PUSH-09 | Avisos de scripts | `notify "mensagem"`, com título, origem, erro e modo silencioso | ✅ `tama-hub notify` | 4 |
| PUSH-10 | Perguntar de scripts | `ask` bloqueia até você responder | ✅ `tama-hub ask` | 4 |
| PUSH-11 | Progresso de tarefa longa | `job start/update/end` numa linha ao vivo | ✅ `tama-hub job` | 4 |
| PUSH-12 | Webhook com token | POST de CI ou cron vira aviso, com imagem e link | ✅ `POST /api/alerts` | 5 |
| PUSH-13 | Vários aparelhos | O aviso chega a todos, com liga e desliga em cada um | ✅ | 5 |

## 8. Código: diff, arquivos e git

Fontes: [diff](https://getmoshi.app/docs/diff-viewer), [arquivos](https://getmoshi.app/docs/files)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| CODE-01 | Ver alterações | Staged, unstaged e novos, com contagem de linhas | ✅ | 4 |
| CODE-02 | Diff no celular | Todos os arquivos numa rolagem, quebra de linha, marcar como visto | ✅ | 4 |
| CODE-03 | Stage e unstage | Por arquivo | ✅ | 4 |
| CODE-04 | Comentar linha | Arquivo, linha e trecho vão para a próxima mensagem | ✅ | 4 |
| CODE-05 | Histórico | Commits da branch, com arquivos e diff | ✅ | 5 |
| CODE-06 | Branches, PR e CI | Branches locais, com PR e checks pelo `gh` | ✅ | 5 |
| CODE-07 | Navegar arquivos | Árvore ao vivo, com sintaxe colorida, também em commits antigos | ✅ | 5 |
| CODE-08 | Prévia de imagem, vídeo e PDF | Alternando com o código-fonte | ✅ PDF pede o poppler no PC | 5 |
| CODE-09 | Enviar e baixar | Arquivos para uma pasta; pasta baixa como zip | ✅ | 5 |
| CODE-10 | Renomear, excluir, copiar caminho | Com confirmação ao excluir | ✅ excluir manda para a lixeira do PC | 5 |
| CODE-11 | Limites de acesso | Só a home e pastas de agentes ativos; exceções e itens ocultos configuráveis | ➖ quem tem acesso já tem um terminal, que abre tudo | 5 |

## 9. Anexos e voz

Fontes: [imagens](https://getmoshi.app/docs/image-paste), [voz](https://getmoshi.app/docs/voice)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| INPUT-01 | Anexar imagem ou arquivo | Câmera, galeria, arquivo ou clipboard, no mesmo envio do texto | ✅ | 4 |
| INPUT-02 | Marcar imagem | Recortar e desenhar, com desfazer | ✅ | 5 |
| INPUT-03 | Ditado | Fala vira texto no campo, revisável antes de enviar | ✅ ² | 4 |
| INPUT-04 | Ditado no aparelho | Modelo offline (Whisper ou Parakeet), sem mandar áudio para fora | ✅ pelo reconhecedor do Android; sem o idioma baixado, só com o seu aceite usa o online | 5 |
| INPUT-05 | Ditado com chave própria | Provedor à escolha ou endpoint compatível com OpenAI | ➖ aceitaria um servidor seu, mas o ditado do Android já cobre | 6 |
| INPUT-06 | Ajustes do ditado | Idioma, envio automático, troca de palavras, repetir se falhar | ✅ | 5 |
| INPUT-07 | Histórico de ditado | Rever e reenviar | ✅ | 5 |
| INPUT-08 | Ler resposta em voz alta | Voz do sistema, pulando código e tabelas | ✅ | 5 |
| INPUT-09 | Vozes externas | ElevenLabs, Gemini ou servidor próprio | ➖ aceitaria um servidor seu, mas a voz do Android já cobre | 6 |

² Além do botão, o microfone do teclado do Android já dita em qualquer campo de texto.

## 10. Preview

Fontes: [preview](https://getmoshi.app/docs/browser-preview), [Mata](https://getmoshi.app/docs/mata)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| PREV-01 | Achar servidores de dev | Lista portas HTTP do PC com título, processo e projeto | ✅ | 5 |
| PREV-02 | Abrir no app | O `localhost` do PC abre no celular, sem URL pública | ✅ | 5 |
| PREV-03 | Comentar elemento | Tocar num elemento manda seletor e URL ao agente | ✅ | 5 |
| PREV-04 | Parar servidor | Com confirmação | ✅ | 5 |
| PREV-05 | Limitar portas | Todas, lista, faixas ou nenhuma | ✅ | 5 |
| PREV-06 | Emulador Android | Ver ao vivo e tocar pelo celular | ➖ fora do uso atual | 6 |
| PREV-07 | Agente usa o emulador | Comandos para ver a tela, tocar e digitar | ➖ fora do uso atual | 6 |
| PREV-08 | Simulador iOS e janelas do Mac | Idem; exige um Mac | ➖ pede um aparelho que você não usa | 6 |

## 11. Gestos e runas

Fontes: [gestos](https://getmoshi.app/docs/gestures), [runas](https://getmoshi.app/docs/runes)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| GEST-01 | Gestos padrão | Um dedo troca janela, dois trocam painel ou sessão, pinça muda a fonte, toque duplo cola | ✅ | 4 |
| GEST-02 | Gestos configuráveis | Toques, deslizes, pinça e botões da barra; restaurar padrão | ✅ deslizes, um, dois e três toques, e botões; a pinça só muda a letra | 5 |
| GEST-03 | Botões de volume | Armar Ctrl, atalho ou runa | ➖ fora do uso atual | 6 |
| GEST-04 | Runas | Desenhar um traço executa uma ação | ➖ fora do uso atual | 6 |
| GEST-05 | Ensinar runas | Três amostras, teste e aviso de formas parecidas | ➖ fora do uso atual | 6 |

## 12. Chief: um agente que coordena os outros

Fontes: [Chief](https://getmoshi.app/docs/chief-of-staff), [vários PCs](https://getmoshi.app/docs/chief-multi-host)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| CHIEF-01 | Nomear e remover | Iniciar um novo ou promover um agente aberto | ➖ fora do uso atual | 6 |
| CHIEF-02 | Conversa única | Chat próprio, com as ações resumidas numa linha | ➖ fora do uso atual | 6 |
| CHIEF-03 | Distribuir trabalho | Lista agentes, manda tarefas e sabe quando terminam ou travam | ➖ fora do uso atual | 6 |
| CHIEF-04 | Abrir agentes | Só quando você pede trabalho novo, com worktree opcional | ➖ fora do uso atual | 6 |
| CHIEF-05 | Aprovação obrigatória | Deploy, exclusão, segredos e dúvidas pedem seu OK; negar é definitivo | ➖ fora do uso atual | 6 |
| CHIEF-06 | Lembretes e checagens | Avisa num horário ou quando a saída de um comando muda | ➖ fora do uso atual; a V1 tem lembretes | 6 |
| CHIEF-07 | Memória, papel e roteiros | Pasta editável com regras, fatos e passo a passo | ➖ fora do uso atual | 6 |
| CHIEF-08 | Usar shells marcados | Roda comandos só no painel com a etiqueta certa | ➖ fora do uso atual | 6 |
| CHIEF-09 | Outros PCs | Permissão por direção, revogável e com registro | ➖ só há um PC em uso | 6 |

## 13. Outros agentes

Fontes: [níveis de suporte](https://getmoshi.app/docs/hooks), [outros agentes](https://getmoshi.app/docs/chat-view-more-agents)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| MULTI-01 | Claude Code | Eventos, respostas e chat completos | ✅ | 2 |
| MULTI-02 | Codex | Idem | ➖ você usa o Claude Code | 6 |
| MULTI-03 | OpenCode | Idem | ➖ você usa o Claude Code | 6 |
| MULTI-04 | Demais agentes | Gemini CLI, Antigravity, Cursor, Kimi, Qwen, Grok, Pi, OMP, OmO, Hermes, Qoder, Droid, Copilot, Amp, Devin, jcode e Goose | ➖ você usa o Claude Code | 6 |
| MULTI-05 | Qualquer agente de terminal | Funciona no terminal, sem integração | ✅ | 3 |

## 14. Hub no PC

Fontes: [instalação](https://getmoshi.app/docs/install-moshi-hook), [opções](https://getmoshi.app/docs/hook-settings), [CLI](https://getmoshi.app/docs/moshi-cli), [skill](https://getmoshi.app/docs/skill)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| HUB-01 | Instalar hooks | Preserva os seus e faz backup | ✅ `tama-hub setup` | 1 |
| HUB-02 | Remover hooks | Um comando desfaz só o que é nosso | ✅ | 2 |
| HUB-03 | Hooks só num projeto | Instala no `settings.local.json` da pasta | ✅ `setup <pasta>` | 5 |
| HUB-04 | Rodar como serviço | Sobe com o sistema e reinicia se cair | ✅ | 2 |
| HUB-05 | Instalação em uma linha | Binário pronto, sem compilar | ➖ exige publicar versões | 5 |
| HUB-06 | Atualização | Automática, só avisar ou desligada; espera pedidos abertos | ➖ exige publicar versões | 5 |
| HUB-07 | Diagnóstico | `doctor` diz o que funciona, por quê e como corrigir | ✅ `tama-hub doctor` | 4 |
| HUB-08 | Opções persistentes | Arquivo de configuração e `set`, também pelo app | ✅ `tama-hub set` e na página | 4 |
| HUB-09 | Ignorar agentes aninhados | Agente aberto por outro não avisa | ✅ | 5 |
| HUB-10 | Git em segundo plano | Fetch periódico, desligado por padrão | ✅ `fetch_minutes` | 6 |
| HUB-11 | macOS, WSL e Windows | Além de Linux | ➖ pede um aparelho que você não usa | 6 |
| HUB-12 | Skill para agentes | Ensina o agente a preparar o PC para o app | ✅ `tama-hub skill` | 6 |

## 15. Segurança

Fontes: [segurança](https://getmoshi.app/docs/security-sync), [criptografia](https://getmoshi.app/docs/e2ee), [pareamento](https://getmoshi.app/docs/host-pairing)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| SEC-01 | Conteúdo ilegível para terceiros | Nenhum servidor no meio lê ou aprova nada | ✅ direto pelo Tailscale | 1 |
| SEC-02 | API autenticada | Tudo exige token; o hub não aceita outros sites | ✅ | 1 |
| SEC-03 | Aparelhos pareados | Um token por aparelho; listar e revogar um só | ✅ | 3 |
| SEC-04 | Biometria | Pedir ao abrir e ao usar chaves | ✅ ao abrir; ainda não há chaves | 3 |
| SEC-05 | Segredos no cofre do sistema | Token e chaves no Android Keystore | ✅ o token; ainda não há chaves | 3 |
| SEC-06 | Chaves SSH | Gerar Ed25519, importar, nomear, copiar a pública | ➖ o hub e o Tailscale já ligam os dois | 6 |
| SEC-07 | Outros usuários do PC | Contas da mesma máquina não acessam o hub | ✅ no Linux | 3 |
| SEC-08 | Sincronizar ajustes | Entre seus aparelhos; credenciais à parte e desligadas | ➖ fora do uso atual | 6 |

## 16. App e aparência

Fontes: [personalização](https://getmoshi.app/docs/personalization), [desktop](https://getmoshi.app/docs/install-desktop)

| ID | Recurso | Pronto quando | tama | Etapa |
|---|---|---|---|---|
| APP-01 | App Android | Celular e tablet | ✅ a tela é a página, dentro do app; avisos, câmera e voz são nativos | 3 |
| APP-02 | Tela inicial | Focada em agentes ou em terminais, à escolha | ✅ | 3 |
| APP-03 | Temas | Claros e escuros, no app inteiro, seguindo o sistema | ✅ | 4 |
| APP-04 | Importar tema | QR, clipboard, link, arquivo ou JSON; paletas do iTerm2 | ➖ fora do uso atual | 6 |
| APP-05 | Fontes | Tamanho e família separados para terminal e chat; importar; CJK de reserva | ✅ tamanho e família por área; CJK fica com o sistema | 5 |
| APP-06 | Cursor e ícone do app | Estilo, piscar e ícones alternativos | ➖ fora do uso atual | 6 |
| APP-07 | Idiomas | Seguir o sistema ou fixar | ➖ a página é só sua, em português | 3 |
| APP-08 | Cliente para PC | Chat, terminal, diff e preview numa janela | ➖ fora do uso atual | 6 |
| APP-09 | Paleta de comandos | Saltar para qualquer aba, painel ou preview no PC | ➖ fora do uso atual | 6 |
| APP-10 | Demonstração | Dados de exemplo para ver o app sem um PC | ➖ fora do uso atual | 6 |

## 17. Recursos do iPhone, em versão Android

O Moshi faz estes no ecossistema da Apple. Você escolheu Android, então o alvo é o
equivalente. O aviso ao vivo da tela de bloqueio está em PUSH-04.

| ID | No Moshi | No tama | Estado | Etapa |
|---|---|---|---|---|
| OS-01 | [Apple Watch](https://getmoshi.app/docs/apple-watch): aprovar, responder e ditar | Wear OS | ➖ pede um aparelho que você não usa | 6 |
| OS-02 | Mostrador do relógio com uso | Complicação do Wear OS | ➖ pede um aparelho que você não usa | 6 |
| OS-03 | Widgets de uso e custo | Widgets do Android | ✅ limites do plano e custo de hoje | 5 |
| OS-04 | [Siri e Atalhos](https://getmoshi.app/docs/siri-shortcuts): mandar e ouvir por voz | Atalhos do app e assistente do Android | 🟡 atalhos no ícone: ditar, última conversa e quadro; falta o assistente | 6 |
| OS-05 | [CarPlay](https://getmoshi.app/docs/carplay) | Android Auto | ➖ pede um aparelho que você não usa | 6 |

## Fora da paridade

Proponho não reproduzir. Se discordar de algum, ele vira item.

- **Licença, planos e limites do plano grátis:** o tama é seu; nada fica bloqueado.
- **Servidor de notificações deles:** o aviso vai direto do PC ao celular.
- **iCloud, Keychain e App Store:** só existem na Apple; SEC-05 e SEC-08 cobrem a função.

## Fora do seu uso

O ➖ marca o que o Moshi tem e não ajudaria hoje, com o motivo na linha. O critério foi
o que você usa: Claude Code, tmux, um PC com Linux e aparelhos Android no Tailscale. Se
algo mudar, como um segundo PC ligado ou outro agente, o item volta para ⬜.

Três continuam parciais:

- **OS-04:** o ícone do app tem atalhos, mas falar com o assistente do Android ainda não
  chega ao tama.
- **AGENT-12:** o Claude Code não informa a semana por modelo.
- **TERM-14:** a tela cheia não tem o anel de botões.

## Etapas

1. **Responder de longe:** o que já funciona.
2. **Conversar (feita):** ler a sessão, mandar mensagem, parar e ver o terminal, na página web. O hub vira serviço.
3. **App Android:** terminal completo, navegação pelo tmux e notificações com resposta.
4. **Revisar o trabalho:** diff, anexos, subagentes, comentários e gestos.
5. **Conforto:** vários PCs, arquivos, preview, uso e custo.
6. **Alcance:** SSH e Mosh, outros agentes e multiplexadores, Chief, relógio, carro e PC.

## Decisões em aberto

1. **Notificação sem Google (PUSH-01).** O app mantém uma conexão própria. No emulador ela
   resiste ao sono profundo; falta confirmar no S25 e no tablet, porque a Samsung encerra
   apps em segundo plano. Se falhar, a alternativa é o Firebase, que passa pelo Google.
2. **V1 e hub (PUSH-09 a PUSH-12).** O hub tem os seus próprios `notify`, `ask` e `job`. Falta
   decidir se `say`, `ask` e progresso da V1 passam a chegar por ele também.
3. **Lugar do pet.** O Moshi não tem um. É a primeira adaptação depois da paridade.

## Limites deste levantamento

- Li as páginas de recursos em versão resumida: cada parágrafo foi cortado em cerca de
  230 a 300 caracteres, e algumas páginas longas não couberam até o fim. Detalhes finos
  precisam ser conferidos na fonte antes de implementar cada item.
- Não li as páginas de solução de problemas nem as específicas de Codex, OpenCode, Cursor,
  Grok, Kimi, Hermes, Pi e OMP. Elas importam a partir da etapa 6.
