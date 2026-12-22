<p align="center">
  <img src="assets/icon.png" width="96" alt="">
</p>

<h1 align="center">lkterm</h1>

<p align="center">
  Terminal para Windows e Linux com <b>abas em árvore</b>, escrito em Rust.<br>
  Uma aba abre abas filhas, e o comando <code>lk</code> deixa um programa controlar as outras abas.
</p>

<p align="center">
  <a href="https://github.com/lkgiovani/lkterm/releases/latest"><img src="https://img.shields.io/github/v/release/lkgiovani/lkterm?label=download&color=db0069" alt="Download"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-130b1e" alt="Windows 10 e 11">
  <img src="https://img.shields.io/badge/Linux-Debian%20%7C%20Ubuntu%20%7C%20Arch-130b1e" alt="Linux: Debian, Ubuntu e Arch">
  <img src="https://img.shields.io/badge/Rust-iced-130b1e" alt="Rust com iced">
  <img src="https://img.shields.io/badge/licen%C3%A7a-MIT-130b1e" alt="Licença MIT">
</p>

<p align="center">
  <a href="https://lkterm.lkgiovani.workers.dev"><b>Página do projeto</b></a> ·
  <a href="docs/manual.md"><b>Manual</b></a> ·
  <a href="https://github.com/lkgiovani/lkterm/releases/latest"><b>Download</b></a>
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
| **[Abas em árvore](docs/manual.md#abas-em-árvore)** | Uma aba abre abas filhas, e as filhas também. A barra mostra a árvore e o estado de cada aba: rodando, com saída nova, terminou bem ou terminou com erro. |
| **[Tela dividida](docs/manual.md#tela-dividida)** | Uma aba divide a tela com uma filha nova, ao lado ou abaixo. Arraste qualquer aba da barra para a tela e solte no lado que quiser: esquerda, direita, cima ou baixo de cada parte. O mouse também muda o tamanho de cada parte. A barra marca as abas de cada divisão. |
| **Mover e renomear** | Arraste uma aba para outro lugar da árvore: filha de outra aba, antes ou depois dela. Uma aba filha vira aba principal, e uma aba principal vira filha. O título de cada aba é seu para mudar. |
| **[Comando `lk`](docs/manual.md#comando-lk)** | Um programa dentro de uma aba cria, lê, espera e fecha outras abas. Assim um agente, como o Claude Code, roda tarefas em abas filhas e lê o resultado. |
| **[Claude em abas filhas](docs/manual.md#claude-em-abas-filhas)** | `lk claude "tarefa"` abre um Claude Code novo em uma aba filha. `lk ask` conversa com ele e devolve só a resposta, para gastar poucos tokens. Um arquivo dá nome às contas. |
| **[Abas do Claude dormem](docs/manual.md#abas-do-claude-que-dormem)** | Uma aba com o Claude parado e fora da tela dorme depois de 30 minutos. O programa fecha e libera a memória. Quando você abre a aba, o Claude volta na mesma conversa. |
| **[Avisos do Claude](docs/manual.md#avisos-do-claude)** | A barra marca o Claude que terminou e o que espera uma resposta sua, o Windows notifica e o ícone pisca na barra de tarefas. `Ctrl+Shift+A` vai para o próximo. |
| **[Paleta de comandos](docs/manual.md#paleta-de-comandos)** | `Ctrl+Shift+P`: digite parte do nome e vá para uma aba, um workspace ou uma ação. |
| **[Busca](docs/manual.md#buscar-no-terminal)** | `Ctrl+Shift+F` acha um texto na tela e no que já subiu. |
| **[Reabrir aba](docs/manual.md#reabrir-uma-aba-fechada)** | `Ctrl+Shift+Z` traz a última aba fechada, na mesma pasta e na mesma conversa do Claude. |
| **[Abrir no VS Code](docs/manual.md#abrir-um-arquivo-no-vs-code)** | `Ctrl` + clique em `src/app.rs:120` abre o arquivo nessa linha, no Windows e no WSL. |
| **[Workspaces](docs/manual.md#workspaces)** | Um workspace guarda as abas da janela: a árvore, as divisões, a pasta de cada terminal e a conversa de cada Claude. Ao abrir o workspace de novo, as abas voltam, e cada Claude volta dormindo. Cada workspace pode ter a sua conta do Claude. |
| **[Perfis](docs/manual.md#perfis)** | PowerShell e cada distribuição Linux do WSL. Cada perfil tem um número e um atalho. Você escolhe nas configurações qual deles abre em uma aba nova. |
| **[Menu do botão direito](docs/manual.md#menu-do-botão-direito)** | No terminal: copiar, colar, dividir, renomear e fechar. Na barra: nova aba, nova filha, escolher o terminal, dividir, renomear, mover, subir, descer e fechar a aba clicada. |
| **Zoom e barra ajustável** | `Ctrl` `+` e `Ctrl` `-` mudam o tamanho de tudo. O mouse muda a largura da barra. O lkterm guarda os dois valores. |
| **Imagem no Claude Code** | `Alt+V` vai para o programa da aba. O Claude Code cola a imagem copiada com ela. |
| **[Arrastar arquivo](docs/manual.md#arrastar-um-arquivo)** | Solte um arquivo do Explorer na janela, e o caminho dele entra na aba: `C:\...` no PowerShell, `/mnt/c/...` no WSL, com aspas quando precisa. |
| **[Atualização](docs/manual.md#configurações)** | A página de configurações procura a versão nova, confere o SHA-256 do instalador e instala. As janelas abertas não fecham. |
| **Instalador** | Instala só para o seu usuário, sem pedir administrador. A desinstalação fica na página de configurações e no Windows. |
| **Sem webview** | Interface nativa com [iced](https://github.com/iced-rs/iced). O renderizador padrão é por software e usa menos memória que o de GPU. |
| **Tema e fonte** | Cores do tema "Midnight Purple 2077" do VS Code e FiraCode Nerd Font, com ligaduras. |

## Instalar

### Windows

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

### Linux

Baixe o arquivo do seu sistema na [página de releases](https://github.com/lkgiovani/lkterm/releases/latest).
Todos são para x86-64.

| Sistema | Arquivo | Comando |
| --- | --- | --- |
| Debian 12, Ubuntu 22.04 ou mais novo | `.deb` | `sudo apt install ./lkterm_<versão>_amd64.deb` |
| Arch | `.pkg.tar.zst` | `sudo pacman -U lkterm-<versão>-1-x86_64.pkg.tar.zst` |
| Outros, com glibc 2.35 ou mais nova | `.tar.gz` | `mkdir -p ~/.local && tar xzf lkterm-<versão>-linux-x64.tar.gz --strip-components=1 -C ~/.local` |

A fonte FiraCode Nerd Font vem junto. No Arch, ela vem do pacote `ttf-firacode-nerd`.

Diferenças no Linux:

- O perfil é o shell da variável `SHELL`.
- O lkterm avisa que há versão nova, mas não se atualiza sozinho. Instale o pacote novo.
- O Claude que espera por você marca a aba e pede atenção na barra de tarefas. A notificação do
  sistema só existe no Windows.

## Primeiros passos

```
lkterm                      # abre o terminal padrão, ou o último workspace
lkterm --workspace NOME     # abre um workspace
lkterm -e <programa> [args] # abre outro programa
```

| Atalho | Ação |
| --- | --- |
| `Ctrl+Shift+T` | Nova aba. |
| `Ctrl+Shift+N` | Nova aba filha da aba atual. |
| `Ctrl+Shift+E` / `Ctrl+Shift+O` | Divide a tela: filha nova à direita / abaixo. |
| `Ctrl+Shift+W` | Fecha a aba atual e as filhas. |
| `Ctrl+Shift+↑` / `Ctrl+Shift+↓` | Aba anterior / próxima. |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copia / cola. |
| `Ctrl+,` | Configurações. |

O botão direito, no terminal ou numa aba da barra, mostra o resto. Todos os atalhos estão no
[manual](docs/manual.md).

### Para os workspaces e o Claude Code

Faça isto uma vez. Sem estes passos, o workspace guarda as abas, mas não a pasta de cada
terminal nem a conversa de cada Claude.

1. Ponha os [hooks do Claude Code](docs/manual.md#abas-do-claude-que-dormem) no `settings.json`
   de cada conta do Claude.
2. Ponha as [linhas que informam a pasta](docs/manual.md#a-pasta-de-cada-terminal) no zsh, no
   tmux e no PowerShell.
3. Para ter uma conta do Claude por workspace, escreva o
   [arquivo de contas](docs/manual.md#contas-do-claude-code).
4. Num shell do WSL, instale o [`lk` do WSL](docs/manual.md#no-wsl).

## Documentação

- [Manual](docs/manual.md): abas, divisões, workspaces, Claude Code, comando `lk`, perfis e configurações.
- [Desenvolvimento](docs/desenvolvimento.md): como é feito, como compilar, testar e publicar.
- [Página do projeto](https://lkterm.lkgiovani.workers.dev): o código está em [`site/`](site), e ela roda na Cloudflare.

## Licença

MIT. Veja o arquivo `LICENSE`. Pode copiar à vontade.

O código em `vendor/` vem de outros projetos. Cada pasta de lá tem a licença do projeto de origem.
