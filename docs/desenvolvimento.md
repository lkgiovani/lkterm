# Desenvolvimento do lkterm

Como o lkterm é feito, como compilar, testar e publicar. Para usar, veja o [manual](manual.md).

## Como é feito

- Interface: [iced](https://github.com/iced-rs/iced), sem webview.
- Emulação de terminal e PTY (ConPTY): [alacritty_terminal](https://github.com/alacritty/alacritty).
- Widget de terminal: fork local do `iced_term` em `vendor/iced_term`. Veja o README de lá.
- Perfil PowerShell: PowerShell 7 (`pwsh.exe`). Sem ele, o Windows PowerShell.
- Fonte: FiraCode Nerd Font. A fonte precisa estar instalada no Windows.
- Atualização: HTTPS dentro do programa, com `ureq` e `rustls`. Instalador feito com Inno Setup.

## Compilar e testar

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

Os testes em `src/app/tests/` usam a janela sem abrir nenhuma: eles montam a tela, clicam
no que ela mostra e digitam. Eles rodam em Linux e macOS, com um `sh` em cada aba.
Para ver a tela de alguns passos, peça as imagens:

```
LKTERM_SHOTS=/tmp/telas cargo test -p lkterm app::tests
```

## Publicar uma versão

```
scripts/release.sh 0.2.0        # grava a versão, faz o commit e a tag
git push origin main v0.2.0     # o GitHub compila e publica
```

A tag inicia o workflow `release`. Ele compila para Windows e Linux, monta o instalador, o `.zip`
e os pacotes, testa tudo e cria a release com os arquivos e as somas SHA-256. A tag precisa ser
igual à versão do `Cargo.toml`. O script cuida disso.

Cada push também roda o workflow `ci`: formato, lints, testes e o mesmo build com instalador.
O teste do instalador (`installer/test.ps1`) instala, atualiza com uma janela aberta e
desinstala na máquina do GitHub.

O instalador usa o [Inno Setup](https://jrsoftware.org/isinfo.php) 6.7 ou mais novo da série 6.
As telas usam as cores do lkterm. As imagens vêm de `installer/wizard.svg` e `assets/icon.svg`:
depois de mudar um deles, rode `scripts/icon.sh`. Para montar à mão no
Windows: `iscc /DAppVersion=0.2.0 installer\lkterm.iss`.

### Pacotes para Linux

O workflow `package` compila no Ubuntu 22.04. Um programa precisa da glibc do sistema onde foi
compilado, ou de uma mais nova, então o sistema antigo serve para mais distribuições.

- `packaging/linux/build.sh` monta o `.tar.gz` e o `.deb` em `dist/`, com a fonte.
- `packaging/linux/PKGBUILD` monta o pacote do Arch a partir do `.tar.gz`.
- `packaging/linux/test.sh` testa um pacote instalado: abre a janela em uma tela virtual e fala
  com ela pelo `lk`. O workflow faz isso no Debian, no Ubuntu e no Arch.

Para montar à mão: `cargo build --release --workspace && packaging/linux/build.sh`.

## Página do projeto

A página do projeto fica em `site/` e roda na Cloudflare, como arquivos estáticos. Ela usa Vite,
React, TypeScript, Tailwind e framer-motion. A configuração da Cloudflare está em
`site/wrangler.jsonc`.

```
cd site
npm install
npm run dev       # abre em http://localhost:5173/
npm run build     # grava em site/dist
npm run preview   # compila e roda como na Cloudflare
npx wrangler login
npm run deploy    # compila e envia para a Cloudflare
```

O build copia as imagens de `docs/` e o ícone para `site/public/img`. Assim a página e o README
mostram as mesmas imagens. A janela do lkterm no topo da página é desenhada em HTML: as cenas
ficam em `site/src/data/scenes.ts`.

## Ícone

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
  app/                a aplicação
    mod.rs            o estado e a abertura da janela
    message.rs        tudo que pode acontecer na janela
    update.rs         o que cada mensagem faz
    view.rs           monta a tela
    events.rs         o que a janela escuta: teclado, mouse, foco
    shortcut.rs       atalhos de teclado
    remote.rs         pedidos do comando lk
    icon.rs           ícone da janela
    tabs/             uma aba, e o que o usuário faz com ela: abrir, dividir, mover,
                      renomear, arrastar, copiar e colar
    claude/           avisos e notificações do Claude, e abas que dormem e acordam
    pages/            o que abre sobre as abas: menu, paleta, busca e configurações
    workspace/        criar e abrir workspaces; saved.rs grava e abre de novo as abas
    tests/            testes que usam a janela sem tela, um arquivo por assunto
  data/               dados e regras, sem desenho
    tabs/             a árvore, as divisões, as sessões do Claude e o arquivo do workspace
    shell/            perfis e distribuições do WSL, programa e ambiente de cada aba,
                      caminhos de arquivo
    system/           instalação, atualização e preferências
    find.rs           a busca da paleta
  view/               partes da tela
    sidebar/          a barra com a árvore e a marca de divisão
    menu/             menu do botão direito e as páginas dele
    palette.rs        paleta de comandos
    search.rs         campo da busca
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
packaging/linux/      pacotes para Linux: .tar.gz, .deb e Arch
installer/            instalador para Windows (Inno Setup) e o teste dele
scripts/win.sh        build e instalação para desenvolvimento
scripts/lk-wsl.sh     o comando lk para um shell do WSL
scripts/release.sh    prepara uma versão
scripts/icon.sh       desenha os arquivos do ícone e as imagens do instalador
.github/workflows/    ci, package (build e instalador) e release
```

Um módulo com partes é uma pasta com `mod.rs`. Testes longos ficam em `tests.rs`, na pasta do
módulo.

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
