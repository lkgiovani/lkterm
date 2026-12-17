<p align="center">
  <img src="assets/icon.png" width="96" alt="">
</p>

<h1 align="center">lkterm</h1>

<p align="center">
  Terminal para Windows com <b>abas em árvore</b>, escrito em Rust.<br>
  Uma aba abre abas filhas, e o comando <code>lk</code> deixa um programa controlar as outras abas.
</p>

<p align="center">
  <a href="https://github.com/lkgiovani/lkterm/releases/latest"><img src="https://img.shields.io/github/v/release/lkgiovani/lkterm?label=download&color=db0069" alt="Download"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-130b1e" alt="Windows 10 e 11">
  <img src="https://img.shields.io/badge/Rust-iced-130b1e" alt="Rust com iced">
  <img src="https://img.shields.io/badge/licen%C3%A7a-MIT-130b1e" alt="Licença MIT">
</p>

<p align="center">
  <img src="docs/arvore.png" width="860" alt="Janela do lkterm: a árvore de abas à esquerda e o PowerShell à direita">
</p>

> [!NOTE]
> Fiz este terminal para o meu gosto e para o meu jeito de trabalhar. O tema, a fonte, os atalhos
> e as abas em árvore são escolhas minhas. Ele não tenta atender todo mundo.
>
> Qualquer pessoa pode copiar, mudar e usar este código como quiser. A licença é MIT.

## Funções

| | |
|---|---|
| **Abas em árvore** | Uma aba abre abas filhas, e as filhas também. A barra mostra a árvore e o estado de cada aba: rodando, com saída nova, terminou bem ou terminou com erro. |
| **Tela dividida** | Uma aba divide a tela com uma filha nova, ao lado ou abaixo. Arraste qualquer aba da barra para a tela e solte no lado que quiser: esquerda, direita, cima ou baixo de cada parte. O mouse também muda o tamanho de cada parte. A barra marca as abas de cada divisão. |
| **Mover e renomear** | Arraste uma aba para outro lugar da árvore: filha de outra aba, antes ou depois dela. Uma aba filha vira aba principal, e uma aba principal vira filha. O título de cada aba é seu para mudar. |
| **Comando `lk`** | Um programa dentro de uma aba cria, lê, espera e fecha outras abas. Assim um agente, como o Claude Code, roda tarefas em abas filhas e lê o resultado. |
| **Claude em abas filhas** | `lk claude "tarefa"` abre um Claude Code novo em uma aba filha. `lk ask` conversa com ele e devolve só a resposta, para gastar poucos tokens. Um arquivo dá nome às contas. |
| **Abas do Claude dormem** | Uma aba com o Claude parado e fora da tela dorme depois de 30 minutos. O programa fecha e libera a memória. Quando você abre a aba, o Claude volta na mesma conversa. |
| **Workspaces** | Um workspace guarda as abas da janela: a árvore, as divisões, a pasta de cada terminal e a conversa de cada Claude. Ao abrir o workspace de novo, as abas voltam, e cada Claude volta dormindo. Cada workspace pode ter a sua conta do Claude. |
| **Perfis** | PowerShell e cada distribuição Linux do WSL. Cada perfil tem um número e um atalho. Você escolhe nas configurações qual deles abre em uma aba nova. |
| **Menu do botão direito** | No terminal: copiar, colar, dividir, renomear e fechar. Na barra: nova aba, nova filha, escolher o terminal, dividir, renomear, mover, subir, descer e fechar a aba clicada. |
| **Zoom e barra ajustável** | `Ctrl` `+` e `Ctrl` `-` mudam o tamanho de tudo. O mouse muda a largura da barra. O lkterm guarda os dois valores. |
| **Imagem no Claude Code** | `Alt+V` vai para o programa da aba. O Claude Code cola a imagem copiada com ela. |
| **Atualização** | A página de configurações procura a versão nova, confere o SHA-256 do instalador e instala. As janelas abertas não fecham. |
| **Instalador** | Instala só para o seu usuário, sem pedir administrador. A desinstalação fica na página de configurações e no Windows. |
| **Sem webview** | Interface nativa com [iced](https://github.com/iced-rs/iced). O renderizador padrão é por software e usa menos memória que o de GPU. |
| **Tema e fonte** | Cores do tema "Midnight Purple 2077" do VS Code e FiraCode Nerd Font, com ligaduras. |

## Instalar

1. Abra a [página de releases](https://github.com/lkgiovani/lkterm/releases/latest).
2. Baixe `lkterm-<versão>-setup.exe` e execute.

O instalador não pede administrador. Ele instala só para o seu usuário, em
`%LOCALAPPDATA%\Programs\lkterm`, e cria um atalho no menu Iniciar.

O programa não tem assinatura digital. Se o Windows mostrar um aviso, escolha "Mais informações"
e depois "Executar assim mesmo".

Requisitos:

- Windows 10 versão 1809 ou mais novo, de 64 bits.
- A fonte [FiraCode Nerd Font](https://www.nerdfonts.com/font-downloads) instalada. O lkterm
  foi feito para ela.

A mesma página tem um arquivo `.zip` com os programas, sem instalador. Extraia e abra
`lkterm.exe`. Essa cópia não se atualiza sozinha.

## Uso

```
lkterm                      # abre o terminal padrão
lkterm -e <programa> [args] # abre outro programa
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
| `z` cinza | A aba dorme. Clique nela para acordar. Veja [Abas do Claude que dormem](#abas-do-claude-que-dormem). |

Uma aba que está em uma divisão tem, no fim da linha, o desenho de uma janela com duas partes.
Veja [Tela dividida](#tela-dividida).

| Atalho | Ação |
| --- | --- |
| `Ctrl+Shift+T` | Nova aba no nível de cima, com o terminal padrão. |
| `Ctrl+Shift+1` a `Ctrl+Shift+9` | Nova aba no nível de cima, com o perfil desse número. |
| `Ctrl+Shift+N` | Nova aba filha da aba atual, com o mesmo perfil dela. |
| `Ctrl+Shift+W` | Fecha a aba atual e todas as filhas. |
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
  <img src="docs/divisao.png" width="860" alt="Tela dividida: a aba web à esquerda e a filha build à direita. Na barra, as duas têm a marca de divisão">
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

O lkterm guarda o zoom, a largura da barra, o terminal padrão e o tempo de sono das abas em `%APPDATA%\lkterm\prefs.json`
(`~/.config/lkterm/prefs.json` no Linux) e usa os mesmos valores na próxima abertura.

## Copiar e colar

| Tecla | Ação |
| --- | --- |
| `Ctrl+Shift+C` | Copia a seleção. |
| `Ctrl+Shift+V` | Cola o texto da área de transferência. |
| `Ctrl+V` | Vai para o programa da aba. O PowerShell cola com ela. |
| `Alt+V` | Vai para o programa da aba. O Claude Code cola uma imagem com ela. |

Para mostrar um print ao Claude Code: copie a imagem (`Win+Shift+S`) e aperte `Alt+V` no Claude.
O próprio Claude Code lê a imagem da área de transferência. O lkterm só entrega a tecla.

## Menu do botão direito

O menu muda com o lugar do clique.

<p align="center">
  <img src="docs/menu.png" width="520" alt="Menu do botão direito na aba web, da barra">
</p>

No terminal:

| Item | Ação |
| --- | --- |
| Copiar | Copia a seleção. Fica cinza quando não há seleção. |
| Colar | Cola o texto da área de transferência. |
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

## Workspaces

Um workspace é um conjunto de abas com nome, por exemplo `pessoal` ou `trabalho`. A janela
de um workspace salva as abas a cada mudança. Quando você abre o workspace de novo, ele abre:

- cada aba no mesmo lugar da árvore, com o título que você deu;
- as divisões da tela, com o mesmo tamanho;
- cada terminal no seu perfil e na sua pasta;
- cada Claude dormindo, na sua conversa. Ele acorda quando você abre a aba.

O nome no alto da árvore abre o menu dos workspaces. Uma janela sem workspace mostra "abas".

**Antes de usar, faça isto uma vez.** Sem estes passos, o workspace guarda as abas, mas não
guarda a pasta nem a conversa do Claude.

1. Ponha os [hooks do Claude Code](#abas-do-claude-que-dormem) no `settings.json` de cada
   conta do Claude. Sem eles, a aba não sabe qual conversa o Claude tem.
2. Para cada terminal que você usa, ponha as linhas que informam a pasta. Veja
   [A pasta de cada terminal](#a-pasta-de-cada-terminal) abaixo: zsh, tmux e PowerShell.
3. Para ter uma conta do Claude por workspace, escreva o
   [arquivo de contas](#contas-do-claude-code).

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

## Configurações

`Ctrl+,` ou a linha "configurações" no fim da barra abre a página. `Esc` volta para a aba.

<p align="center">
  <img src="docs/configuracoes.png" width="760" alt="Página de configurações: terminal padrão, versão, atualização e desinstalar">
</p>

**Terminal padrão.** Um botão para cada perfil. O perfil marcado é o de uma aba nova: a
primeira aba da janela, o botão `+` da barra e `Ctrl+Shift+T`. Uma aba filha abre com o
terminal da aba mãe. O lkterm guarda a escolha pelo nome do perfil. Se esse perfil sumir,
por exemplo uma distribuição removida, vale o primeiro da lista.

**Abas do Claude.** O tempo que uma aba com o Claude parado espera, fora da tela, antes de
dormir: Nunca, 10 min, 30 min, 1 h ou 2 h. O padrão é 30 min.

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

## Comando `lk`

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

### Claude Code em abas filhas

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
Copie o [`config.example.json`](config.example.json) e mude os nomes:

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
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "lk hook >/dev/null 2>&1 || true" }] }]
  }
}
```

- `lk hook` lê o que o Claude Code passa ao hook e avisa a aba: sessão nova, prompt,
  resposta pronta, fim da sessão. Ele não imprime nada.
- Fora do lkterm, ele não faz nada.
- O `|| true` protege o Claude quando o `lk` não existe ou é de uma versão sem `hook`.
- Um Claude aberto antes dos hooks não dorme até mandar o primeiro prompt.
- A aba volta com `claude --resume`. Argumentos do começo, como `--model`, não voltam.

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

## Como é feito

- Interface: [iced](https://github.com/iced-rs/iced), sem webview.
- Emulação de terminal e PTY (ConPTY): [alacritty_terminal](https://github.com/alacritty/alacritty).
- Widget de terminal: fork local do `iced_term` em `vendor/iced_term`. Veja o README de lá.
- Perfil PowerShell: PowerShell 7 (`pwsh.exe`). Sem ele, o Windows PowerShell.
- Fonte: FiraCode Nerd Font. A fonte precisa estar instalada no Windows.
- Atualização: HTTPS dentro do programa, com `ureq` e `rustls`. Instalador feito com Inno Setup.

## Desenvolvimento

O código fica no WSL. O build para Windows também roda no WSL, e o `.exe` abre no Windows.

Requisitos, uma vez:

1. Rust com o alvo Windows: `rustup target add x86_64-pc-windows-gnullvm`
2. [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases) (variante `ucrt-ubuntu-x86_64`)
   extraído em `~/.local/opt/llvm-mingw`. Outro caminho: defina `LLVM_MINGW`.

Comandos:

```
scripts/win.sh                      # compila em debug e abre no Windows
scripts/win.sh --release            # compila otimizado e abre
scripts/win.sh --release --detach   # abre e devolve o terminal
scripts/win.sh --no-run             # só compila
scripts/win.sh -- -e cmd.exe        # passa argumentos para o lkterm
cargo test --workspace              # testes
```

O script copia `lkterm-dev.exe` e `lk.exe` para `%LOCALAPPDATA%\lkterm-dev\` antes de abrir.
Ele não fecha uma janela do lkterm que já está aberta. Essa janela continua na versão antiga,
e o arquivo antigo (`lkterm-dev.old-<número>.exe`) some em uma instalação depois que ela fechar.

O build Linux (`cargo run`) também abre a janela, pelo WSLg. Ele serve para testar a lógica
das abas sem abrir nada no Windows.

Os testes em `src/app/tests.rs` usam a janela sem abrir nenhuma: eles montam a tela, clicam
no que ela mostra e digitam. Eles rodam em Linux e macOS, com um `sh` em cada aba.
Para ver a tela de alguns passos, peça as imagens:

```
LKTERM_SHOTS=/tmp/telas cargo test -p lkterm app::tests
```

### Publicar uma versão

```
scripts/release.sh 0.2.0        # grava a versão, faz o commit e a tag
git push origin main v0.2.0     # o GitHub compila e publica
```

A tag inicia o workflow `release`. Ele compila para Windows, monta o instalador e o `.zip`,
testa o instalador e cria a release com os arquivos e as somas SHA-256. A tag precisa ser igual
à versão do `Cargo.toml`. O script cuida disso.

Cada push também roda o workflow `ci`: formato, lints, testes e o mesmo build com instalador.
O teste do instalador (`installer/test.ps1`) instala, atualiza com uma janela aberta e
desinstala na máquina do GitHub.

O instalador usa o [Inno Setup](https://jrsoftware.org/isinfo.php). Para montar à mão no
Windows: `iscc /DAppVersion=0.2.0 installer\lkterm.iss`.

### Ícone

Os desenhos são `assets/icon.svg` e `assets/icon-small.svg`. O segundo é para os tamanhos
pequenos: só o logo, maior. Depois de mudar um deles, rode `scripts/icon.sh`. Ele grava
`assets/icon.png` e `assets/icon.ico`, e precisa do `resvg` (`cargo install resvg`).

O `build.rs` põe o ícone dentro do `lkterm.exe`. A janela pega o ícone de lá.

Estrutura:

```
Cargo.toml            workspace, versões em comum e o pacote da janela
build.rs              põe o ícone no lkterm.exe
src/                  a janela (binário lkterm)
  main.rs             ponto de entrada
  app.rs              estado, mensagens e o que a janela mostra
  app/tab.rs          uma aba: terminal, título, estado do programa
  app/tabs.rs         abrir, selecionar e fechar abas
  app/arrange.rs      mover, renomear e dividir a tela
  app/shortcut.rs     atalhos de teclado
  app/remote.rs       pedidos do comando lk
  app/sleep.rs        abas do Claude que dormem e acordam
  app/workspace.rs    salvar e abrir de novo as abas de um workspace
  app/settings.rs     página de configurações: terminal padrão, sono, atualizar e desinstalar
  app/icon.rs         ícone da janela
  app/tests.rs        testes que usam a janela sem tela
  data/               dados e regras, sem desenho
    tree.rs           a árvore de abas
    agent.rs          as sessões do Claude de cada aba, pelos hooks
    split.rs          as abas que dividem a tela
    profile.rs        perfis e distribuições do WSL
    launch.rs         programa e ambiente de cada aba
    prefs.rs          zoom, largura da barra, terminal padrão e sono, salvos em arquivo
    workspace.rs      o arquivo de cada workspace
    update.rs         procura, baixa e instala uma versão nova
    install.rs        como esta cópia foi instalada, e o desinstalador
  view/               partes da tela
    sidebar.rs        a barra com a árvore e a marca de divisão
    menu.rs           menu do botão direito e a página de escolher o terminal
    welcome.rs        tela sem abas
    asleep.rs         aviso sobre o terminal de uma aba que dorme
    settings.rs       página de configurações
  widget/             widgets que o iced não tem
    context_area.rs   área que informa onde o botão direito foi apertado
    drag_area.rs      área que o usuário arrasta, e a marca do lugar de soltar
    drop_layer.rs     lugares da tela para soltar o que é arrastado
  theme.rs            cores e fonte
crates/               pacotes próprios; a pasta tem o nome do pacote
  lk/                 o comando lk
  lkterm_ipc/         protocolo, cliente e servidor do canal local, e o arquivo de contas
vendor/               código de terceiros com mudanças
  iced_term/          fork do widget de terminal; lê a pasta atual (OSC 7)
  iced_tiny_skia/     renderizador do iced com duas correções
tests/renderer.rs     teste do renderizador: redesenhar uma parte não muda o resto
assets/               ícone: desenhos, .png, .ico e o arquivo de recursos do Windows
config.example.json   exemplo do arquivo de contas do lk claude
docs/                 imagens deste README
installer/            instalador para Windows (Inno Setup) e o teste dele
scripts/win.sh        build e instalação para desenvolvimento
scripts/lk-wsl.sh     o comando lk para um shell do WSL
scripts/release.sh    prepara uma versão
scripts/icon.sh       desenha os arquivos do ícone
.github/workflows/    ci, package (build e instalador) e release
```

A organização segue projetos conhecidos em Rust:

- Raiz com o binário e pacotes irmãos, e `src/` dividido em estado, dados, telas e widgets:
  [halloy](https://github.com/squidowl/halloy), um app feito com iced.
- Pasta `crates/` com o nome do pacote igual ao nome da pasta, e versões em comum no
  `Cargo.toml` da raiz: [zed](https://github.com/zed-industries/zed).
- Código de terceiros separado do código próprio: [wezterm](https://github.com/wezterm/wezterm)
  usa `deps/` para isso.

`vendor/iced_tiny_skia` é uma cópia do renderizador do iced, com duas correções: desenhar texto
com a tela cheia era lento, e a sombra de um menu escurecia o menu a cada passagem do mouse.
Veja o README de lá. Ela não faz parte do workspace.

## Licença

MIT. Veja o arquivo `LICENSE`. Pode copiar à vontade.

O código em `vendor/` vem de outros projetos. Cada pasta de lá tem a licença do projeto de origem.
