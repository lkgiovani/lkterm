# Manual do lkterm

Tudo o que o lkterm faz, e como usar. Para instalar, veja o [README](../README.md).

- [Abrir](#abrir)
- [Abas em árvore](#abas-em-árvore)
- [Tela dividida](#tela-dividida)
- [Workspaces](#workspaces)
- [Claude Code](#claude-code)
- [Paleta de comandos](#paleta-de-comandos)
- [Buscar no terminal](#buscar-no-terminal)
- [Abrir um arquivo no VS Code](#abrir-um-arquivo-no-vs-code)
- [Comando lk](#comando-lk)
- [Perfis](#perfis)
- [Menu do botão direito](#menu-do-botão-direito)
- [Copiar e colar](#copiar-e-colar)
- [Roda do mouse](#roda-do-mouse)
- [Tamanho](#tamanho)
- [Configurações](#configurações)

## Abrir

```
lkterm                      # abre o terminal padrão
lkterm -e <programa> [args] # abre outro programa
lkterm --workspace NOME     # abre um workspace
```

O renderizador padrão é por software (`tiny-skia`), que usa menos memória.
Defina `ICED_BACKEND=wgpu` para usar a GPU.

## Abas em árvore

A barra à esquerda mostra a árvore. Cada linha tem o estado, o número e o título da aba.

| Marca | Significado |
| --- | --- |
| `●` roxo | A aba na tela, ou uma aba parada que você já viu. |
| `●` verde | A aba imprimiu algo que você ainda não viu. |
| `✓` cinza | O programa terminou com código 0. |
| `✗` vermelho | O programa terminou com outro código. |
| `!` amarelo | O Claude da aba espera uma resposta sua. Veja [Avisos do Claude](#avisos-do-claude). |
| `◆` verde | O Claude da aba terminou, e você ainda não viu. |
| `z` cinza | A aba dorme. Clique nela para acordar. Veja [Abas do Claude que dormem](#abas-do-claude-que-dormem). |

Uma aba que está em uma divisão tem, no fim da linha, o desenho de uma janela com duas partes.
Veja [Tela dividida](#tela-dividida).

| Atalho | Ação |
| --- | --- |
| `Ctrl+Shift+T` | Nova aba no nível de cima, com o terminal padrão. |
| `Ctrl+Shift+1` a `Ctrl+Shift+9` | Nova aba no nível de cima, com o perfil desse número. |
| `Ctrl+Shift+N` | Nova aba filha da aba atual, com o mesmo perfil dela. |
| `Ctrl+Shift+W` | Fecha a aba atual e todas as filhas. |
| `Ctrl+Shift+Z` | Reabre a última aba fechada. |
| `Ctrl+Shift+A` | Vai para a próxima aba com um Claude que precisa de você. |
| `Ctrl+Shift+F` | [Busca](#buscar-no-terminal) no terminal da aba. |
| `Ctrl+Shift+P` | Abre a [paleta de comandos](#paleta-de-comandos). |
| `Ctrl+Shift+↑` / `Ctrl+Shift+↓` | Aba anterior / próxima, na ordem da árvore. |
| `Ctrl+Shift+E` | Divide a tela: uma filha nova à direita da aba atual. |
| `Ctrl+Shift+O` | Divide a tela: uma filha nova abaixo da aba atual. |
| `Ctrl+Shift+R` | Renomeia a aba atual. |
| `Ctrl+Shift+M` | Move a aba atual para baixo de outra aba. |
| `Ctrl+Shift+PgUp` / `Ctrl+Shift+PgDn` | Sobe / desce a aba atual entre as irmãs. |

No topo da barra, o botão `+` abre uma aba nova com o terminal padrão, e o botão `×` fecha
a aba atual e as filhas.
A janela continua aberta quando a última aba fecha. Ela mostra um botão para cada perfil.
Os atalhos, a barra e o `lk` continuam funcionando. Feche a janela pelo `×` dela.

### Reabrir uma aba fechada

`Ctrl+Shift+Z` abre de novo a última aba fechada, com as filhas que fecharam junto. Aperte outra
vez para a anterior. A janela lembra das últimas 20.

- Um shell volta na mesma pasta. O texto da tela e o programa que rodava nele não voltam.
- Uma aba com o Claude volta na mesma conversa. As filhas com o Claude voltam dormindo.
- Uma aba que um programa fechou com `lk close` não entra na lista.
- A lista acaba quando a janela fecha.

### Renomear uma aba

`Ctrl+Shift+R`, ou o item Renomear aba do menu, abre um campo no lugar do título.
O título antigo fica selecionado: digite o novo por cima.

- `Enter` aceita.
- `Esc`, ou um clique fora do campo, cancela.
- Um título vazio devolve o título que o programa da aba escolhe.

Um título escolhido por você fica. O programa da aba não muda mais o título.

### Mover uma aba

A aba vai com todas as filhas dela. Há três jeitos.

**Arrastar.** Segure o botão esquerdo em uma aba da barra e arraste. A barra marca o lugar
onde a aba vai ficar:

| Onde você solta | Marca | Resultado |
| --- | --- | --- |
| No meio de uma aba | Moldura em volta dela | A aba arrastada vira a última filha dela. |
| Na borda de cima de uma aba | Linha acima dela | A aba arrastada fica logo antes dela, com a mesma mãe. |
| Na borda de baixo de uma aba | Linha abaixo dela | A aba arrastada fica logo depois dela. Se ela tem filhas, a aba arrastada vira a primeira filha. |
| No espaço livre abaixo das abas | Linha no fim da lista | A aba arrastada vira a última aba principal. |

- Para tirar uma filha da mãe, solte no espaço livre abaixo das abas. Ela vira aba principal,
  no fim. Para escolher o lugar, solte na borda de uma aba principal.
- Uma aba não entra no próprio ramo: sobre ela e sobre as filhas dela não aparece marca.
- `Esc` cancela. Soltar sobre o título da barra também não muda nada.
- Soltar sobre a tela não move a aba na árvore: divide a tela. Veja [Tela dividida](#tela-dividida).
- Um clique sem arrastar continua selecionando a aba.

**Subir e descer.** `Ctrl+Shift+PgUp` e `Ctrl+Shift+PgDn`, ou os itens Mover para cima e
Mover para baixo do menu, trocam a aba de lugar com a irmã vizinha.

**Escolher a mãe.**

1. Aperte `Ctrl+Shift+M`, ou escolha Mover para outra aba… no menu da aba.
2. Clique na aba que vai ser a mãe. A aba movida vira a última filha dela.

Enquanto você escolhe, a barra mostra dois botões. O botão "aba principal" leva a aba para
o nível de cima. O botão "cancelar" e a tecla `Esc` não mudam nada.
O item Tornar aba principal do menu faz o mesmo que o botão, em um passo.

Por este caminho, uma mãe pode ir para baixo de uma filha dela. A filha escolhida toma o
lugar da mãe, e a mãe vira filha dela. As outras filhas continuam com a mãe.

## Tela dividida

Uma divisão mostra duas ou mais abas ao mesmo tempo. As abas continuam na árvore,
no mesmo lugar: dividir a tela não move nenhuma aba.

<p align="center">
  <img src="divisao.png" width="860" alt="Tela dividida: a aba web à esquerda e a filha build à direita. Na barra, as duas têm a marca de divisão">
</p>

| Ação | Como |
| --- | --- |
| Filha nova à direita | `Ctrl+Shift+E`, ou Dividir à direita no menu. |
| Filha nova abaixo | `Ctrl+Shift+O`, ou Dividir abaixo no menu. |
| Aba que já existe, com o mouse | Arraste a aba da barra para a tela e solte em um lado de uma parte. |
| Aba que já existe, pelo menu | Botão direito nela, na barra: Mostrar à direita da aba atual, ou Mostrar abaixo da aba atual. |
| Tirar uma aba da divisão | Tirar da divisão, no menu. A aba sai da tela, e as outras continuam divididas. |
| Mudar o tamanho | Arraste a linha entre duas partes. |

**Arrastar para a tela.** Segure o botão esquerdo em uma aba da barra e leve o mouse para
a tela. Cada aba que está na tela tem quatro lados: esquerda, direita, cima e baixo. A metade
mais perto do mouse fica roxa: a aba arrastada entra ali quando você solta, e recebe as teclas.

- Com uma aba sozinha na tela, o primeiro arrasto cria a divisão.
- Uma aba que já está na divisão também é arrastada, pela barra, para outro lado de outra parte.
- Uma aba que vem de outra divisão sai de lá.
- A parte da própria aba arrastada não é um lugar para ela: ali não aparece marca.
- `Esc` cancela.

**Como a divisão funciona.**

- A parte com a moldura roxa recebe as teclas. Um clique em outra parte muda isso.
- A filha nova usa o perfil da aba mãe.
- Clique em qualquer aba da divisão, na barra, e a divisão inteira volta para a tela.
  Uma aba fora da divisão aparece sozinha.
- Na barra, cada aba da divisão tem o desenho de uma janela com duas partes, no fim da linha.
  O desenho fica lá também quando a divisão não está na tela. Pare o mouse nele para ver
  com quais abas ela divide a tela.
- Uma divisão pode ser dividida de novo. Cada aba fica em uma divisão só.
- Quando uma aba da divisão fecha, as outras ficam com o espaço dela.
- Uma aba tirada da divisão continua aberta. Clique nela, na barra, para ver a aba sozinha.
  A aba que ficou com o espaço dela recebe as teclas.

## Workspaces

Um workspace é um conjunto de abas com nome, por exemplo `pessoal` ou `trabalho`. A janela
de um workspace salva as abas a cada mudança. Quando você abre o workspace de novo, ele abre:

- cada aba no mesmo lugar da árvore, com o título que você deu;
- as divisões da tela, com o mesmo tamanho;
- cada terminal no seu perfil e na sua pasta;
- cada Claude dormindo, na sua conversa. Ele acorda quando você abre a aba.

O nome no alto da árvore abre o menu dos workspaces. Uma janela sem workspace mostra "abas".

| Item | O que faz |
|---|---|
| Um nome | Abre esse workspace em uma janela nova. Se outra janela já tem ele aberto, ela vem para a frente. |
| Salvar abas como workspace… | Em uma janela sem workspace: dá um nome às abas desta janela. |
| Novo workspace… | Em uma janela com workspace: cria um workspace vazio em uma janela nova. |
| Conta do Claude… | A conta das abas novas deste workspace. Só aparece quando o arquivo de contas existe. |

O nome usa letras, números, espaços, `-` e `_`, até 40 caracteres. Digite e aperte `Enter`.
`Esc` cancela.

**Ao abrir.** O lkterm abre o último workspace que você usou, se nenhuma outra janela está com
ele. `lkterm --workspace NOME` abre um workspace pelo nome. `lkterm -e programa` abre sem
workspace.

**A conta.** As contas são as do [arquivo de contas](#contas-do-claude-code). Cada aba nova do
workspace recebe as variáveis da conta, como `CLAUDE_CONFIG_DIR`. Assim um `claude` digitado em
qualquer aba usa essa conta. A conta de `lk claude --account` vale mais.

Cada workspace é um arquivo JSON em `%APPDATA%\lkterm\workspaces` (no Linux,
`~/.config/lkterm/workspaces`).

### Antes de usar

Faça isto uma vez. Sem estes passos, o workspace guarda as abas, mas não guarda a pasta nem a conversa do Claude.

1. Ponha os [hooks do Claude Code](#abas-do-claude-que-dormem) no `settings.json` de cada
   conta do Claude. Sem eles, a aba não sabe qual conversa o Claude tem.
2. Para cada terminal que você usa, ponha as linhas que informam a pasta. Veja
   [A pasta de cada terminal](#a-pasta-de-cada-terminal) abaixo: zsh, tmux e PowerShell.
3. Para ter uma conta do Claude por workspace, escreva o
   [arquivo de contas](#contas-do-claude-code).

### A pasta de cada terminal

O terminal informa a pasta atual ao lkterm por uma sequência de escape (OSC 7). Sem ela, a aba
volta na pasta em que abriu. Para o zsh, no fim do `~/.zshrc`:

```zsh
_lkterm_cwd() {
  local seq=$'\e]7;file://'"${HOST}${PWD}"$'\a'
  if [[ -n "$TMUX" ]]; then
    printf '\ePtmux;\e%s\e\\' "$seq"
  else
    printf '%s' "$seq"
  fi
}
autoload -Uz add-zsh-hook
add-zsh-hook precmd _lkterm_cwd
```

Se você usa o tmux, ponha também esta linha no `~/.tmux.conf`. Sem ela, o tmux não deixa a
sequência passar:

```
set -g allow-passthrough on
```

Depois, rode `tmux source-file ~/.tmux.conf` ou abra o tmux de novo.

Para o PowerShell, no fim do perfil (`$PROFILE`):

```powershell
if (-not $global:LktermPrompt) {
    $global:LktermPrompt = $function:prompt
    function global:prompt {
        $location = $executionContext.SessionState.Path.CurrentLocation
        if ($location.Provider.Name -eq 'FileSystem') {
            $path = $location.ProviderPath -replace '\\', '/'
            [Console]::Write("$([char]27)]7;file://$env:COMPUTERNAME/$path$([char]7)")
        }
        & $global:LktermPrompt
    }
}
```

Abra um terminal novo depois de mudar esses arquivos.

### Um Claude que caiu

Quando o programa de uma aba termina com erro e o Claude dela não
encerrou a sessão, a aba dorme em vez de fechar. Isso acontece, por exemplo, com
`wsl --shutdown`. Abra a aba para continuar a conversa.

## Claude Code

O lkterm foi feito para rodar vários Claude Code ao mesmo tempo. Um Claude abre outro numa aba filha, cada aba usa a conta certa, e um Claude parado dorme para liberar a memória.

### Claude em abas filhas

Um Claude abre outro com dois comandos:

```
id=$(lk claude "rode os testes e corrija o que falhar")
lk ask $id                          # espera e imprime o que o filho escreveu
lk ask $id "agora faça o commit"    # digita, espera e imprime só a resposta
lk close $id
```

Com `lk claude --split right "tarefa"`, o filho aparece ao lado do pai, e você vê os dois.

O `ask` existe para gastar pouco. A tela de um Claude Code tem muito desenho, e um agente
paga por cada linha que lê. Por isso o `ask` não imprime a tela inteira. Ele tira:

- o que um `ask` anterior já mostrou;
- as linhas vazias;
- o eco do texto que ele mesmo digitou;
- a caixa de entrada e as linhas de estado no fim da tela.

Os limites:

- A aba está quieta quando fica 3 segundos sem imprimir. Mude com `--idle`.
- Ele mostra as últimas 40 linhas novas. Mude com `--lines`. Para ver tudo, use `lk read ID --all`.
- Depois de 100 segundos ele imprime o que tem e sai com código 124. Mude com `--timeout`.
  Chame `lk ask ID` de novo para ver o resto.

O `ask` funciona com qualquer programa, não só com o Claude Code.

Para todo Claude Code da máquina saber disso, coloque estas linhas no `~/.claude/CLAUDE.md`:

```markdown
## lkterm
Quando `lk id` imprime um número, esta sessão roda em uma aba do lkterm.
Para delegar uma tarefa a outro Claude, em uma aba filha que o usuário vê:
- `id=$(lk claude "tarefa")` abre o filho e imprime o número da aba.
- `lk ask $id` espera e imprime só o que é novo. `lk ask $id "texto"` digita antes.
- `lk close $id` fecha a aba. `lk --help` mostra o resto.
```

### Contas do Claude Code

O Claude Code guarda cada conta em uma pasta, e a variável `CLAUDE_CONFIG_DIR` escolhe a pasta.
O `lk claude` trata disso assim:

- Sem `--account`, o filho usa a conta do pai. O `lk` repassa o `CLAUDE_CONFIG_DIR` de quem chamou.
- Com `--account NOME`, o filho usa as variáveis dessa conta.

As contas ficam em um arquivo que você escreve: `%APPDATA%\lkterm\config.json`.
Copie o [`config.example.json`](../config.example.json) e mude os nomes:

```json
{
  "claude": {
    "command": ["claude"],
    "accounts": {
      "pessoal": {},
      "trabalho": { "CLAUDE_CONFIG_DIR": "/home/voce/.claude-trabalho" }
    }
  }
}
```

- `accounts`: cada conta é um nome e as variáveis de ambiente dela.
  Uma conta vazia (`{}`) é a conta padrão do Claude Code, sem variável.
- `command`: o programa e os primeiros argumentos. O padrão é `["claude"]`.
- Sem o arquivo, o `lk claude` funciona: ele roda `claude` na conta do pai.

```
lk claude --account trabalho "revise o PR aberto"
```

### Avisos do Claude

A barra mostra qual Claude precisa de você:

- `!` amarelo: ele espera uma resposta, por exemplo uma permissão. O Claude Code avisa uns
  6 segundos depois do pedido. A marca sai quando você digita na aba.
- `◆` verde: ele terminou enquanto você olhava outra coisa. A marca sai quando você abre a aba,
  ou quando outro Claude lê a resposta com `lk ask` ou `lk read`.

`Ctrl+Shift+A` vai para a próxima aba com marca: primeiro as que esperam, depois as que
terminaram.

Se o lkterm está sem foco, o Windows mostra uma notificação com o nome da aba, e o ícone pisca na
barra de tarefas. Um clique na notificação abre a aba. Ela some quando você vê a aba ou responde.
O fim de um Claude aberto com `lk claude` não avisa: quem abriu lê a resposta. Desligue a
notificação ou o ícone em [Configurações](#configurações).

Se a notificação não aparece, veja se o "Não incomodar" do Windows está ligado, e se o lkterm está
ativo em Configurações do Windows > Sistema > Notificações.

Os avisos precisam dos [hooks](#abas-do-claude-que-dormem). O hook `Notification` é o da marca `!`.

### Abas do Claude que dormem

Cada Claude Code ocupa uns 200 MB de memória, mesmo parado. Uma aba com o Claude parado dorme:

- O programa da aba fecha, e a memória volta para o sistema.
- A aba fica na árvore, com a marca `z`, e guarda o texto da tela.
- Quando você abre a aba, ela acorda: o lkterm roda `claude --resume` com a mesma conversa,
  na mesma pasta e na mesma conta. Uma aba que era um shell com o Claude dentro volta para o
  shell quando o Claude termina.

Uma aba dorme sozinha quando tudo isto vale:

- O Claude terminou a resposta e espera você.
- A aba está fora da tela. Uma aba que divide a tela com a aba atual está na tela.
- Ninguém mexeu nela pelo tempo das [Configurações](#configurações): 30 minutos no padrão.
  Saída nova, uma tecla e um `lk read`, `lk ask` ou `lk wait` nela contam como uso.
- A aba tem um Claude só.

Para fazer dormir na hora, use o botão direito na aba ou `lk sleep ID`. Uma aba dormindo na
tela mostra um aviso com o botão Acordar. Um `lk send` ou `lk ask` com texto para uma aba que
dorme acorda a aba e dá erro: mande de novo quando o Claude estiver pronto.

O lkterm sabe da conversa pelos hooks do Claude Code. Coloque isto no `settings.json` de cada
conta (`~/.claude/settings.json`, ou o da pasta de `CLAUDE_CONFIG_DIR`). Se o arquivo já tem
`hooks`, junte as listas:

```json
{
  "hooks": {
    "SessionStart": [{ "hooks": [{ "type": "command", "command": "lk hook >/dev/null 2>&1 || true" }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "lk hook >/dev/null 2>&1 || true" }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "lk hook >/dev/null 2>&1 || true" }] }],
    "Notification": [{ "matcher": "permission_prompt|elicitation_dialog|elicitation_url_dialog", "hooks": [{ "type": "command", "command": "lk hook >/dev/null 2>&1 || true" }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "lk hook >/dev/null 2>&1 || true" }] }]
  }
}
```

- `lk hook` lê o que o Claude Code passa ao hook e avisa a aba: sessão nova, prompt,
  pedido de permissão, resposta pronta, fim da sessão. Ele não imprime nada.
- Fora do lkterm, ele não faz nada.
- O `|| true` protege o Claude quando o `lk` não existe ou é de uma versão sem `hook`.
- Um Claude aberto antes dos hooks não dorme até mandar o primeiro prompt.
- A aba volta com `claude --resume`. Argumentos do começo, como `--model`, não voltam.

## Paleta de comandos

`Ctrl+Shift+P` abre uma lista com as outras abas, as ações e os workspaces. Digite uma parte do
nome: acentos e maiúsculas não importam, e as palavras podem vir em qualquer ordem. `aba 3` acha
a aba 3.

- `↑` e `↓` escolhem, `Enter` vai. Um clique também.
- `Esc`, `Ctrl+Shift+P` ou um clique fora fecham.

## Buscar no terminal

`Ctrl+Shift+F`, ou o item Buscar do menu, abre um campo no canto da aba. A busca olha a tela e
o texto que já subiu, sem diferenciar maiúsculas. Ela começa pelo fim, ou pelo texto selecionado.

- `Enter` ou o botão `↑`: o resultado de cima.
- `Shift+Enter` ou o botão `↓`: o resultado de baixo.
- `Esc` fecha. O último resultado fica selecionado, pronto para copiar.

Um programa que usa a tela inteira, como o `vim`, só tem a tela atual para a busca.

## Abrir um arquivo no VS Code

Segure `Ctrl` e passe o mouse em um caminho, como `src/app.rs:120`. Ele fica sublinhado. O clique
abre o arquivo no VS Code, na linha.

- Formatos: `pasta/arquivo.rs`, `arquivo.rs:12`, `arquivo.rs:12:5` e `arquivo.cs(12,5)`.
- Um caminho relativo vale a partir da pasta do Claude da aba, ou da pasta do shell. Para a pasta
  do shell, veja [A pasta de cada terminal](#a-pasta-de-cada-terminal).
- Numa aba do WSL, o arquivo abre no VS Code ligado ao WSL. Isso usa a extensão WSL do VS Code.
- O VS Code pode pedir uma confirmação para abrir o arquivo.
- Nada acontece quando o arquivo não existe. Um nome com espaço não vira link.

## Comando lk

O `lk` controla a árvore de dentro de uma aba. Ele fica na mesma pasta do `lkterm`,
e o lkterm coloca essa pasta no `PATH` de cada aba.

```
lk spawn [--title T] [--profile P] [--cwd DIR] [--parent ID | --root] [--split right|below|left|above] [--focus] [-- programa args]
lk claude [--account NOME] [--title T] [--profile P] [--cwd DIR] [--parent ID | --root] [--split right|below|left|above] [--focus] [tarefa] [-- args]
lk ask ID [--idle SEGUNDOS] [--timeout SEGUNDOS] [--lines N] [texto]
lk profiles
lk list [--json]
lk read ID [--lines N | --all]
lk send ID [--enter] texto
lk wait ID [--idle SEGUNDOS] [--timeout SEGUNDOS]
lk close ID
lk move ID (--parent ID | --root | --before ID | --after ID)
lk focus ID
lk title TITULO [--id ID]
lk sleep ID [--branch]
lk wake ID
lk hook
lk id
```

- `spawn` cria uma filha da aba onde ele roda e imprime o número da aba nova.
  A aba nova abre em segundo plano. Ela usa o perfil da aba mãe, ou o de `--profile`.
  Com `--root`, sem mãe, ela usa o terminal padrão.
  Sem programa, ela abre o shell do perfil.
  Com `--split`, a aba nova divide a tela com a mãe e fica no lado pedido:
  `right`, `below`, `left` ou `above`.
  As teclas continuam onde estavam.
- `claude` abre uma filha com um Claude Code novo e imprime o número da aba.
  A tarefa é a primeira mensagem para ele.
- `ask` digita o texto na aba, espera a aba ficar quieta e imprime só o que é novo.
  Sem texto, ele espera e imprime o que mudou desde o último `ask` nessa aba.
- `profiles` lista os nomes dos perfis.
- `read` imprime o texto da aba: as últimas 100 linhas, ou tudo com `--all`.
- `send` digita o texto na aba. `--enter` aperta Enter no fim.
- `wait` espera o programa da aba terminar. Com `--idle`, ele também para quando a aba
  fica esse tempo sem imprimir. Com `--timeout`, ele desiste e sai com código 124.
- `close` fecha a aba e todas as filhas.
- `move` leva a aba, com as filhas dela, para outro lugar da árvore: última filha de `--parent`,
  fim do nível de cima com `--root`, ou logo antes ou depois de outra aba com `--before` e `--after`.
- `sleep` faz a aba dormir. Com `--branch`, as filhas com o Claude parado dormem também.
- `wake` acorda a aba.
- `hook` é para os hooks do Claude Code. Veja [Abas do Claude que dormem](#abas-do-claude-que-dormem).

Exemplo, um pai que roda duas tarefas e lê o resultado:

```
a=$(lk spawn --title testes -- cargo test)
b=$(lk spawn --title lint -- cargo clippy)
lk wait $a; lk wait $b
lk list
lk read $a --lines 40
lk close $a; lk close $b
```

### No WSL

O `lk` é um programa de Windows. Em um shell do WSL, instale o script que chama o `lk.exe`:

```
install -m 755 scripts/lk-wsl.sh ~/.local/bin/lk
```

O script faz duas coisas que o `lk.exe` sozinho não faz:

- Ele passa o `PATH` do shell para a aba nova. O programa da aba é achado do mesmo jeito
  que no shell que chamou.
- Dentro do tmux, ele pega as variáveis da aba no cliente do tmux. Um shell dentro do tmux
  não recebe as variáveis da aba, então o `lk.exe` sozinho não sabe em qual aba está.

Sem o script, chame `lk.exe`. Funciona em uma aba de WSL fora do tmux.

Em uma aba de WSL, a filha roda na mesma distribuição e na mesma pasta:

```
cd ~/projeto
lk spawn --title testes -- make test     # roda no Ubuntu, em ~/projeto
```

De uma aba do PowerShell, escolha o perfil:

```
lk spawn --profile Ubuntu -- uname -sr
```

O programa de uma aba de WSL recebe os argumentos exatos: nenhum shell divide ou expande
de novo. Antes dele roda um `sh` de login, que lê o `/etc/profile` e o `~/.profile`.
O `.zshrc` e o `.bashrc` não são lidos. Com o script acima, o `PATH` do shell que chamou
vai na frente.

Como funciona: a janela escuta em um canal local (named pipe no Windows) com o nome
`lkterm-<pid>`. Cada aba recebe `LKTERM_SOCKET` (o nome do canal) e `LKTERM_ID` (o número
da aba). Cada pedido é uma linha de JSON, e a resposta também. O protocolo está em `crates/lkterm_ipc`.
As variáveis passam entre o Windows e o WSL pelo `WSLENV`.

## Perfis

Um perfil é um tipo de terminal. Cada perfil tem um número, na ordem abaixo:

- `PowerShell`, sempre o primeiro.
- Um perfil para cada distribuição do WSL, com a distribuição padrão primeiro.
  As distribuições internas do Docker Desktop e do Rancher Desktop não aparecem.

| Para abrir | Como |
| --- | --- |
| Uma aba com o terminal padrão | O botão `+` da barra, `Ctrl+Shift+T`, ou Nova aba no menu. |
| Uma aba com outro perfil | `Ctrl+Shift+` o número do perfil, ou Escolher terminal… no menu. |
| Uma filha com o terminal da mãe | `Ctrl+Shift+N`, ou Nova filha no menu. |
| Uma filha com outro perfil | Escolher terminal… no menu da aba. |

O terminal padrão é o PowerShell, até você escolher outro em [Configurações](#configurações).

A lista vem do registro do Windows (`HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`),
lida quando o lkterm abre. Uma aba de WSL roda `wsl.exe -d <distribuição> --cd ~`.

Uma aba aberta pela janela some quando o shell termina.
Uma aba aberta pelo `lk` fica na árvore depois que o programa termina, para o resultado poder ser lido.
Uma aba com filhas também fica. Feche com `lk close` ou `Ctrl+Shift+W`.

## Menu do botão direito

O menu muda com o lugar do clique.

<p align="center">
  <img src="menu.png" width="520" alt="Menu do botão direito na aba web, da barra">
</p>

No terminal:

| Item | Ação |
| --- | --- |
| Copiar | Copia a seleção. Fica cinza quando não há seleção. |
| Colar | Cola o texto da área de transferência. |
| Buscar | Abre a [busca](#buscar-no-terminal). |
| Dividir à direita / Dividir abaixo | Abre uma filha nova e mostra as duas abas juntas. |
| Tirar da divisão | Tira a aba da tela. As outras continuam divididas. Só aparece em uma aba dividida. |
| Renomear aba | Abre o campo do título na barra. |
| Fechar aba | Fecha a aba atual e todas as filhas. |

Em uma divisão, o menu vale para a parte clicada. Ela passa a receber as teclas.

Em uma aba da barra:

| Item | Ação |
| --- | --- |
| Nova aba | Nova aba no nível de cima, com o terminal padrão. |
| Nova filha | Nova aba filha da aba clicada, com o mesmo terminal dela. |
| Escolher terminal… | Troca os itens do menu por uma lista: Nova aba e Nova filha para cada perfil. "‹ Voltar" mostra o menu de antes. Só aparece quando há mais de um perfil. |
| Dividir à direita / Dividir abaixo | Na aba atual: abre uma filha nova e mostra as duas juntas. |
| Mostrar à direita da aba atual / Mostrar abaixo da aba atual | Em outra aba: ela divide a tela com a aba atual. |
| Tirar da divisão | Tira a aba da divisão. As outras continuam juntas. Só aparece em uma aba dividida. |
| Dormir | Fecha o Claude da aba e guarda o texto. Só aparece em uma aba com Claude. Fica cinza enquanto o Claude trabalha. |
| Acordar | Abre de novo o Claude da aba, na mesma conversa. Só aparece em uma aba que dorme. |
| Dormir com as filhas | Faz dormir a aba e cada filha com o Claude parado. Só aparece quando uma filha pode dormir. |
| Renomear aba | Abre o campo do título. |
| Mover para outra aba… | Depois, clique na aba que vai ser a mãe. |
| Tornar aba principal | Leva a aba para o nível de cima. Fica cinza em uma aba que já está lá. |
| Mover para cima / Mover para baixo | Troca a aba de lugar com a irmã vizinha. Fica cinza na ponta. |
| Fechar aba | Fecha a aba clicada e todas as filhas. |

A aba clicada não precisa ser a aba atual. Ela fica destacada enquanto o menu está aberto.

No espaço livre da barra, o menu só tem os itens Nova aba e Escolher terminal….

`Esc` ou um clique fora fecha o menu. Com o menu aberto, as teclas não vão para o programa.
O item Colar cola texto. Para uma imagem no Claude Code, use `Alt+V`.

## Copiar e colar

| Tecla | Ação |
| --- | --- |
| `Ctrl+Shift+C` | Copia a seleção. |
| `Ctrl+Shift+V` | Cola o texto da área de transferência. |
| `Ctrl+V` | Vai para o programa da aba. O PowerShell cola com ela. |
| `Alt+V` | Vai para o programa da aba. O Claude Code cola uma imagem com ela. |

Para mostrar um print ao Claude Code: copie a imagem (`Win+Shift+S`) e aperte `Alt+V` no Claude.
O próprio Claude Code lê a imagem da área de transferência. O lkterm só entrega a tecla.

### Copiar de um programa que usa o mouse

O Claude Code em tela inteira, o `vim` e o `tmux` podem receber o mouse. Então quem seleciona é o
programa, e não o lkterm.

- Se o programa copia a seleção (OSC 52), o texto vai para a área de transferência do Windows. O
  item Copiar do menu também usa esse texto.
- Segure `Shift` e arraste para selecionar pelo lkterm, em qualquer programa. Depois use
  `Ctrl+Shift+C` ou o menu.

### Arrastar um arquivo

Arraste um arquivo do Explorer para a janela. O caminho dele entra na aba em foco, como se você
digitasse, seguido de um espaço. Arraste vários arquivos de uma vez para ter um caminho atrás do
outro. O lkterm não aperta Enter.

O caminho sai no formato do shell da aba:

| Aba | Arquivo | Texto |
| --- | --- | --- |
| PowerShell | `C:\projetos\notas.txt` | `C:\projetos\notas.txt` |
| PowerShell | `C:\Meus Arquivos\foto.png` | `'C:\Meus Arquivos\foto.png'` |
| WSL | `C:\projetos\notas.txt` | `/mnt/c/projetos/notas.txt` |
| WSL | `C:\Meus Arquivos\foto.png` | `'/mnt/c/Meus Arquivos/foto.png'` |
| WSL | `\\wsl.localhost\Ubuntu\home\eu\a.rs` | `/home/eu/a.rs` |

As aspas aparecem só quando o nome tem um espaço, um acento ou um símbolo que o shell lê.

O caminho entra como uma colagem. Assim o Claude Code anexa uma imagem arrastada, como faz com
`Alt+V`. Com a tela dividida, o caminho vai para o painel em foco: clique nele antes, se precisar.
Uma aba dormindo e a página de configurações não recebem o caminho.

## Roda do mouse

| Programa da aba | O que a roda faz |
| --- | --- |
| Shell, ou programa que escreve linha por linha | Mostra as linhas que já saíram da tela. |
| Programa de tela cheia que pediu o mouse, como o Claude Code | A roda vai para o programa. Ele rola o próprio texto. |
| Programa de tela cheia que não pediu o mouse, como o `less` | O programa recebe seta para cima e seta para baixo. |

Com `Shift`, a roda mostra as linhas do próprio terminal, também quando o programa pediu o mouse.
Um programa de tela cheia não deixa linhas no terminal, então ali o `Shift` não muda nada.

## Tamanho

| Ação | Como |
| --- | --- |
| Aumentar tudo | `Ctrl` `+` ou `Ctrl` `=` |
| Diminuir tudo | `Ctrl` `-` |
| Tamanho normal | `Ctrl` `0` |
| Largura da barra | Arraste a linha entre a barra e o terminal. |
| Largura normal da barra | Duplo clique nessa linha. |

O zoom muda o texto do terminal e a barra lateral juntos. Ele vai de 50% a 300%.
A barra vai de 120 a 600 de largura.

Durante o arraste só a barra se mexe. O terminal muda de largura uma vez, quando você solta.
Assim o programa da aba recebe um tamanho novo, e não um para cada passo do mouse.

O lkterm guarda o zoom, a largura da barra, o terminal padrão, o tempo de sono das abas e o último workspace em `%APPDATA%\lkterm\prefs.json`
(`~/.config/lkterm/prefs.json` no Linux) e usa os mesmos valores na próxima abertura.

## Configurações

`Ctrl+,` ou a linha "configurações" no fim da barra abre a página. `Esc` volta para a aba.

<p align="center">
  <img src="configuracoes.png" width="760" alt="Página de configurações: terminal padrão, versão, atualização e desinstalar">
</p>

**Terminal padrão.** Um botão para cada perfil. O perfil marcado é o de uma aba nova: a
primeira aba da janela, o botão `+` da barra e `Ctrl+Shift+T`. Uma aba filha abre com o
terminal da aba mãe. O lkterm guarda a escolha pelo nome do perfil. Se esse perfil sumir,
por exemplo uma distribuição removida, vale o primeiro da lista.

**Abas do Claude.** O tempo que uma aba com o Claude parado espera, fora da tela, antes de
dormir: Nunca, 10 min, 30 min, 1 h ou 2 h. O padrão é 30 min.

**Avisos do Claude.** Liga e desliga a notificação do Windows e o ícone que pisca na barra de
tarefas. As marcas na barra aparecem sempre.

**Workspaces.** A lista dos workspaces, com um botão "Apagar" em cada um. Apagar não fecha
nenhuma aba: as abas desta janela só deixam de ser salvas. Um workspace aberto em outra janela
não é apagado.

**Atualização.** "Procurar atualização" pergunta ao GitHub qual é a versão mais nova. Se houver
uma, "Atualizar" baixa o instalador, confere o SHA-256 dele e instala sem perguntas. A procura
só acontece quando você pede.

A atualização não fecha as janelas abertas. Elas continuam na versão antiga até você fechar.
Uma janela nova já abre na versão nova.

**Desinstalar.** "Desinstalar" remove o programa, o atalho e as preferências. A janela fecha, e
o desinstalador espera você fechar as outras janelas do lkterm. O lkterm também aparece em
"Aplicativos instalados" do Windows, e sai por lá do mesmo jeito.

Uma cópia que veio do `.zip` não tem instalador. Nela a página mostra a versão nova e abre a
página de download.
