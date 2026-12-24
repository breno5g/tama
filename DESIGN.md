# DESIGN.md · tama V2

> Se este arquivo e o código discordarem, o código vale até a pessoa decidir. Anote o conflito em Perguntas em aberto.

Vale para a V2: a página do hub (`hub/web`) e o app Android. A V1, no terminal, mantém o visual e os bichos dela.

## Produto

Central para acompanhar e responder, do celular ou do tablet, às conversas do Claude Code que rodam no computador.
Trabalho da tela mais usada: mostrar o que espera por você e deixar responder ali mesmo.

## Público e voz

- O autor, longe do computador (assumido: uma pessoa só).
- Português (Brasil) e inglês, como a V1. O que vem do Claude aparece no idioma em que veio.
- Frases curtas. Botões dizem o que acontece ("Permitir edição"). Erros são diretos, sem piada (regra da família).

## Clima

Sólido, preciso, premium (da família). Nunca como: um painel SaaS, um tema hacker ou neon, uma lista de JSON.

## Marca

Design system source: `~/Development/projects/design-system` (Graticule). O app carrega a marca inteira: superfícies,
cores e fontes próprias, claro e escuro. As peças móveis entraram lá em 2026-12-24
(`guide-mobile.html`); `design/v2/mobile.css` guarda só o que é do tama.

## Referências

- **Moshi** (getmoshi.app). Pegar: conversas agrupadas pelo que pedem; responder da lista; ações resumidas que abrem;
  uma fila só de teclas no terminal; colunas ajustáveis no tablet. Evitar: verde em tudo; aprovar edição vendo só o
  nome do arquivo; falha de conexão calada; linhas largas demais; diff cortado.
- As referências do Graticule (PrimoDock, Nothing, Playdate e Panic) valem aqui.

## Restrições

- Android 12 ou mais novo, celular a partir de 360 px e tablet nos dois sentidos. A tela é uma página dentro do app.
- Toque de 44 px de altura; contraste AA; tudo com nome para leitor de tela; respeita movimento reduzido.
- Uma coluna no celular, duas no tablet em pé (a partir de 700 px), três deitado (a partir de 1100 px).
- As fontes precisam ir junto com o hub: a página não busca nada fora dele.

## Decisões

- 2026-12-24 — Base no Graticule, a pedido do autor, que quer usar este primeiro app móvel para melhorar o sistema.
- 2026-12-24 — O protótipo não altera o design system: as peças novas ficam em `design/v2/mobile.css` até a aprovação.
- 2026-12-24 — O pedido traz a prova: o diff ou o comando inteiro, com quebra de linha, junto dos botões.
- 2026-12-24 — O autor viu três caminhos mais próximos do Moshi (caixa de entrada, uma de cada vez, sem tela inicial) e
  manteve a primeira versão, no estilo atual do Graticule.
- 2026-12-24 — Organização: início para conversas, Computador para o que é do PC, Ajustes para preferências. Tocar no título
  da conversa abre as opções dela. Opções e confirmações abrem numa folha, embaixo no celular e no centro no tablet.
- 2026-12-24 — As peças seguem a largura do painel, não a da tela. Teclas do terminal: sete num painel estreito, separadas por
  uso (o autor achou as oito coladas), dez a partir de 700 px, e o resto em "Mais teclas".
- 2026-12-24 — Com menos de 560 px de altura (teclado aberto, celular deitado) o pedido entra na conversa e rola com ela, com o
  diff inteiro antes dos botões. Só a barra do app e a caixa de mensagem ficam presas.
- 2026-12-24 — Toda tela é conferida também com a letra "Muito grande" e com nomes longos. Nome longo quebra ou termina em "…",
  nunca empurra a tela. Letra maior pede tokens em rem no app; no protótipo é um atalho em `scaleText()`.
- 2026-12-24 — Numa folha que rola, a ação principal fica presa embaixo. Folha com três ações rola inteira.
- 2026-12-24 — "Terminal" e "código" continuam como dois botões na barra da conversa, mesmo cortando o título no celular: o autor
  prefere os dois a um toque.
- 2026-12-24 — Visual do protótipo confirmado pelo autor. Peças móveis aprovadas e levadas ao Graticule: 9 peças, 3
  variantes e 4 valores, com a JetBrains Mono para código, sem ligaduras. O protótipo passou a usar as oficiais.
- 2026-12-24 — O que espera por você aparece sempre no início, inclusive a pergunta de um script.
- 2026-12-24 — Âmbar espera você, jade está ao vivo ou deu certo, vermelho falhou. Sem conexão, nada fica em jade "ao vivo".
- 2026-12-24 — No app, o título da conversa é o que o Claude Code dá a ela; sem ele, o nome da pasta. Os 9 pontos mostram
  quanto do contexto já foi usado (escolha provisória).
- 2026-12-24 — Com um pedido aberto, escrever na caixa nega o pedido e manda o texto como motivo; o campo separado saiu.
- 2026-12-24 — Com pouca altura, o pedido rola e os botões ficam presos à vista, em vez de rolarem com a conversa.
- 2026-12-24 — Terminal com uma barra só, igual à caixa de mensagem: teclas que deslizam e, no fim, ⋮ e teclado. O resto
  (janela, letra, setas, tela cheia) foi para a folha do ⋮. O autor achou as três faixas de antes cruas perto do Moshi.
- 2026-12-24 — Listas de ações e escolhas são folhas, não telas cheias. Tela cheia fica para arquivo, preview, imagem e quadro.
- 2026-12-24 — Em Ajustes, nome à esquerda e escolha à direita; liga e desliga é interruptor. As seções abrem já abertas.
- 2026-12-24 — O raciocínio entre duas ações entra no grupo delas; "Ouvir" é um ícone, só na resposta final.
- 2026-12-24 — O terminal é escuro nos dois temas: as cores dos programas supõem fundo escuro.
- 2026-12-24 — A partir de 1000 px, o código fica ao lado da conversa ou do terminal. As divisórias se arrastam e cada
  aparelho guarda as suas larguras; toque duplo volta ao original.
- 2026-12-24 — A busca abre no lugar da barra da lista e nada embaixo se move. Agrupar as sessões foi para Ajustes.
- 2026-12-24 — Um arquivo alterado cabe numa linha: nome, linhas, visto e stage. "Modificado" saiu: as linhas já dizem.
- 2026-12-24 — O anel de foco nunca é cortado: o que rola deixa 4 px antes do primeiro item, ou o anel fica por dentro.
- 2026-12-24 — Em tela larga sem conversa aberta, o lado direito mostra o Quadro, em colunas que quebram em vez de rolar.
- 2026-12-24 — Comparação com o Moshi, tela a tela, decidida pelo autor em 50 pontos. **Fica:** pedido com o diff na lista,
  mascote, ações numa linha, "Pensando" com Parar, negar escrevendo, quebra de linha no diff, ⋮ do terminal, ‹ › de janela,
  "Abertos aqui" pelo título, três colunas e Quadro. **Fora:** botão flutuante, menu de filtro, balão verde, faixa de
  aprovação sem o diff, fundo em cada tecla, prévia da barra, árvore de arquivos, gaveta sobre a conversa.
- 2026-12-24 — Lista em duas abas, Conversas e Terminais. O que espera por você fica acima, nas duas; a busca olha as duas.
  Na linha entram a branch e um * para mudanças sem commit; saíram modelo e contexto. Pronta há mais de 30 min vira parada,
  e as paradas são só um número até alguém abrir.
- 2026-12-24 — Copiar e Ouvir ficam sob a resposta final. Ao ler para trás no celular, a caixa de mensagem vira só os botões.
- 2026-12-24 — Uma opção escolhida acende o cartão inteiro, com ✓; a bolinha saiu.
- 2026-12-24 — O terminal se ajusta à tela por padrão; dá para desligar no ⋮. As quatro setas viraram uma tecla.
- 2026-12-24 — Código: abas em ícones embaixo, com nomes por extenso opcionais em Ajustes; sintaxe colorida no diff; Buscar,
  Receber e Enviar só em Branches; a pasta aparece só pelo nome.
- 2026-12-24 — Ajustes numa página só, em cartões com ícone neutro: cor continua reservada para estado. Da arrumação da lista
  ficou só agrupar. Computador em quatro partes (Uso, Saúde, Servidores, Conexão), cada uma com o seu desenho.
- 2026-12-24 — Arquivos com etiqueta: a extensão num quadrado, com a cor do tipo de arquivo, longe de verde, âmbar e vermelho.
  As cores do código e o balão neutro continuam como estavam.
- 2026-12-24 — Nas três colunas, a do meio é um cartão arredondado.
- 2026-12-24 — Avisos: o título é o nome da conversa e o projeto vai na linha de cima. O pedido aparece em até 70 letras; o
  que o Claude faz a cada passo fica de fora, porque acordaria o celular a cada ferramenta. Com um turno em andamento,
  "Conectado ao PC" some.
- 2026-12-24 — Ícone: a coruja da família sobre jade, escolhida entre ela, o "t" do letreiro e os nove pontos. Na barra do
  topo e no ícone de uma cor só vai um desenho mais simples, porque os detalhes borram.
- 2026-12-24 — Gestos do terminal: um toque abre o teclado, dois colam, três não fazem nada até alguém escolher (ligado, o
  toque duplo espera pelo terceiro), e dois dedos para baixo fecham o teclado. Nenhum toque aperta tecla. Segurar, parar a
  rolagem e tocar num link ou numa seleção não contam.
- 2026-12-24 — O projeto de uma conversa é o repositório, mesmo quando o Claude está numa subpasta.
- 2026-12-24 — O app continua a se chamar "tama". Os nove pontos mostram o contexto usado, agora em definitivo.
- 2026-12-24 — O cartão com linhas, os números grandes e as colunas por dia ficam só no tama, até outro app precisar deles.
- 2026-12-24 — Pedidos e fins de turno vibram, além de tocar: com o celular no modo Vibrar, um pedido passava despercebido.
- 2026-12-24 — Mascotes da V2: a coruja, que é o padrão e o ícone, e o gato, o original da V1. Os outros bichos da V1 e os dois
  esboços guardados no Graticule não entram. Cada aparelho guarda a sua escolha.
- 2026-12-24 — A mascote escolhida também pode ir para o ícone e os avisos, com um interruptor à parte: ao trocar o ícone, o Android
  pode tirá-lo da tela inicial.
- 2026-12-24 — O que o Claude quer mostrar fica na conversa, com uma prévia grande (`tama-hub show`): vê-se sem tocar. A primeira
  versão, uma linha com "Abrir" acima da mensagem, foi recusada pelo autor. O aviso abre direto; com o autor no PC, chega sem som.
- 2026-12-24 — A lista de um select é do tama, não do Android: folha embaixo no celular, lista junto do campo a partir de 700 px,
  com a escolhida acesa e ✓. Continua um `<select>`; num WebView antigo, aparece a do Android.
- 2026-12-24 — O voltar do Android segue os níveis, não o histórico: fecha o que está por cima, vai para a conversa ou a lista, e
  só na lista sai do app.
- 2026-12-24 — O que espera na fila do Claude aparece acima de "Pensando", numa linha, com "Enviar agora". Só existe enquanto há
  algo na fila.
- 2026-12-24 — Fechar um terminal fica onde se procura: ✕ na linha de Terminais, no ⋮ do terminal e nas opções da conversa. Em
  Conversas não há ✕: um toque errado encerraria o Claude, e Arquivar já tira a conversa da frente.
- 2026-12-24 — Organizar o tmux tem dois passos, a sessão e a janela, com uma linha para cada coisa; renomear só abre o campo
  ao tocar. A versão com tudo à vista tinha 26 controles para três janelas.
- 2026-12-24 — As imagens da conversa ficam juntas numa galeria, aberta pelo menu do título ou por qualquer imagem do chat. As
  capturas das ferramentas têm aba própria, para não encher a das que o Claude mostrou.
- 2026-12-24 — O app se conecta sozinho, lendo o QR code; antes mandava abrir o navegador, e o autor achou ruim. O código também
  aparece em qualquer aparelho já conectado, para não depender de estar no PC. Ler o QR não pede confirmação; um link aberto
  por outro app pede.
- 2026-12-24 — A tela de conexão é nativa, com a letra do sistema: sem o hub, a página e as fontes dela não existem.
- 2026-12-24 — QR code sempre preto no branco, nos dois temas. Com pouca altura ele encolhe, e os botões rolam em vez de cobri-lo.

## Perguntas em aberto

- Temas de cor do app: adiados pelo autor. As opções estão em `design/v2/cores.html`.
