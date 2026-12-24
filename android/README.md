# tama para Android

Mostra na tela de notificações o que os agentes precisam de você, e deixa
responder dali mesmo. Conversa e terminal ainda são a página do
[hub](../hub/README.md), aberta dentro do app.

Fala direto com o PC pelo Tailscale. Não usa Firebase nem outro servidor.
Só o leitor de QR code é do Google Play Services: ele lê no aparelho, e o app não manda dados de uso ao Google.

## Instalando

Requer Android 12 ou mais novo, o Tailscale ligado no aparelho e o hub rodando no PC.

Baixe o `.apk` da [última release](https://github.com/breno5g/tama/releases/latest) no
aparelho, abra-o e permita a instalação. As versões seguintes instalam por cima.

Depois, abra o app e toque em **Ler QR code**. O código aparece no PC, com `tama-hub pair`,
ou em outro aparelho já conectado, em **Ajustes › Aparelhos com acesso › Adicionar
aparelho**. Se a câmera não servir, copie o link de um desses lugares e toque em **Colar
link**. Quem já abriu a página no navegador também pode tocar em **Usar no app tama**.

Aceite as notificações e a exceção de bateria: sem ela
o Android corta a rede quando o aparelho dorme.

## Notificações

| Aviso | Dá para fazer |
|---|---|
| Pedido de permissão | Permitir ou negar |
| Pergunta | Escolher uma opção ou escrever |
| Plano, comando longo ou várias perguntas | Tocar para ler inteiro e responder |
| Turno terminado | Mandar a próxima mensagem ou silenciar a sessão |
| Turno em andamento, com cronômetro | Parar ou silenciar a sessão |
| Aviso de um [script](../hub/README.md#avisos-de-scripts) | Abrir o link, se tiver; `--silent` chega sem som |
| Tarefa de um script, com progresso e cronômetro | Só acompanhar |

Com a tela bloqueada, o conteúdo fica escondido e responder pede desbloqueio. Um comando que
não cabe inteiro no aviso nunca mostra **Permitir**.

Cada tipo tem um canal: para silenciar os turnos terminados, por exemplo,
desligue-o nas configurações de notificação do Android. **Silenciar este PC**, na
página, corta tudo menos pedidos e perguntas, em todos os aparelhos.

Em **Aparelhos com acesso**, na página:

- **Desligar avisos** cala um aparelho por completo, até os pedidos. Dá para fazer de
  qualquer outro. Ao ligar de novo, nada chega atrasado.
- **Com o app aberto na tela** escolhe entre avisar como sempre, mostrar sem som ou não
  mostrar. Os pedidos que ficaram sem resposta aparecem quando você sai do app.
- **Tocar numa notificação** abre a conversa ou o item na lista inicial.

Arquivos baixados pela aba Código vão para a pasta Downloads do aparelho.

## Câmera e voz

No Chat, **＋** tira foto, escolhe arquivos ou anexa a imagem copiada. **Marcar**
recorta e desenha na imagem antes do envio. A foto fica também na galeria.

**Ditar** escreve o que você fala no campo, para conferir antes de enviar. Termina
quando você toca de novo ou fica em silêncio. O reconhecimento é o do Android, no
próprio aparelho. Se o idioma não estiver baixado, o app pergunta se pode usar o
serviço online, que pode mandar o áudio ao Google ou ao fabricante. A escolha se desfaz no **＋**.

**Ouvir** lê a resposta com a voz do sistema, sem código nem tabelas. O idioma dos
dois se escolhe no **＋**.

Em **＋ › Ditado e voz**, o ditado pode ser enviado sozinho e trocar palavras que ele
costuma errar. Os últimos 30 ditados ficam no aparelho, em **Ditados anteriores**.

## Widget

**Uso e custo** mostra na tela inicial os limites do plano e o custo de hoje. Atualiza
quando há novidade no PC, a cada meia hora ou com um toque.

## Atalhos

Segure o ícone do tama: **Ditar** abre a última conversa já ouvindo, e há também **Última
conversa** e **Quadro**. Arraste um deles para a tela inicial para ter um botão só dele.

## Links

`tama://open/t/<sessão do tmux>` abre a sessão no app; `/<número>` no fim escolhe a
janela. Também há `tama://open/s/<sessão do Claude>` e `tama://open/p/<painel>`. Um link
só mostra a tela, nunca digita nada.

## Segurança

O app tem um acesso só dele, que você tira em **Aparelhos com acesso** ou com
`tama-hub revoke` no PC. O token fica cifrado com uma chave do Android Keystore.
Na mesma lista, dá para pedir digital ou PIN ao abrir o app; ele pergunta de novo
depois de um minuto fora da tela. As notificações continuam aparecendo.

## Como fica conectado

Um serviço mantém uma conexão aberta com `/api/notices`, que só fala quando há
algo a avisar (e um sinal a cada 4 minutos). Ele reconecta quando a rede muda, e
um alarme confere a conexão a cada 10 minutos. Volta sozinho depois de reiniciar o aparelho.

## Compilando

```bash
./gradlew testDebugUnitTest lintDebug
./gradlew assembleDebug
tailscale file cp app/build/outputs/apk/debug/app-debug.apk NOME-DO-APARELHO:
```

O arquivo chega como uma notificação do Tailscale. Um APK compilado aqui e o da release
têm assinaturas diferentes: para trocar um pelo outro, desinstale o app e pareie de novo.

## Lançando uma versão

Só sai release quando a versão muda. Por ora, só o patch sobe: `0.17` → `0.17.1` → `0.17.2`.

1. Em `app/build.gradle.kts`, mude `versionName` e some 1 em `versionCode`.
2. Faça o commit e envie a tag com o mesmo número:

```bash
git tag v0.17.1 && git push origin v0.17.1
```

A action [Release](../.github/workflows/release.yml) testa, compila, assina e publica o
APK. Ela para se a tag e o `versionName` não baterem.

A chave fica nos secrets `TAMA_KEYSTORE_BASE64` e `TAMA_KEYSTORE_PASSWORD`. Guarde uma cópia
fora do GitHub, que não a devolve: sem ela, nenhuma versão nova instala por cima da atual.
