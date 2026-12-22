import { useState } from "react";
import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import {
  ArrowDownToLine,
  BellRing,
  Check,
  Command,
  Copy,
  Cpu,
  FileCode,
  FolderTree,
  Layers,
  Minus,
  MoonStar,
  Plus,
  RefreshCw,
  Search,
  SkipForward,
  SquareSplitHorizontal,
  SquareTerminal,
  Terminal,
  Undo2,
} from "lucide-react";
import { FaGithub } from "react-icons/fa";
import { Button, Heading, Reveal, Section } from "@/components/ui";
import { asset, links } from "@/data/links";
import { cn } from "@/lib/utils";

/* ---------- three short points under the window ---------- */

const points = [
  [Cpu, "Nativo e leve", "Rust com iced, sem webview. O renderizador padrão é por software e usa pouca memória."],
  [SquareTerminal, "PowerShell e WSL", "Um perfil para o PowerShell e um para cada distribuição do WSL, cada um com o seu atalho."],
  [RefreshCw, "Atualiza sozinho", "Baixa a versão nova, confere o SHA-256 e instala. As janelas abertas não fecham."],
] as const;

export function Points() {
  return (
    <Section className="pt-16 sm:pt-20">
      <div className="grid gap-10 sm:grid-cols-3">
        {points.map(([Icon, title, text]) => (
          <Reveal key={title}>
            <div className="flex items-center gap-2.5 text-[15px] font-medium">
              <Icon className="size-4 text-dim" />
              {title}
            </div>
            <p className="mt-2 text-[15px] leading-relaxed text-dim">{text}</p>
          </Reveal>
        ))}
      </div>
    </Section>
  );
}

/* ---------- the features, as tabs with a screenshot ---------- */

const features = [
  {
    icon: FolderTree,
    name: "Abas em árvore",
    text: "Uma aba abre filhas, e as filhas também. Cada linha mostra se o programa roda, tem saída nova, terminou bem ou falhou. Arraste uma aba para mudar o lugar dela na árvore.",
    image: "img/arvore.png",
    fit: "cover",
  },
  {
    icon: SquareSplitHorizontal,
    name: "Tela dividida",
    text: "Arraste uma aba da barra para a tela e solte no lado que quiser. A barra marca as abas de cada divisão, também quando ela não está na tela.",
    image: "img/divisao.png",
    fit: "cover",
  },
  {
    icon: Layers,
    name: "Menu do botão direito",
    text: "No terminal: copiar, colar, dividir e renomear. Na barra: nova aba, nova filha, escolher o terminal, mover, dormir e fechar.",
    image: "img/menu.png",
    fit: "contain",
  },
  {
    icon: Terminal,
    name: "Configurações",
    text: "O terminal padrão, o tempo antes de uma aba do Claude dormir, os workspaces e a atualização, numa página só. Ctrl+, abre.",
    image: "img/configuracoes.png",
    fit: "contain",
  },
];

export function Features() {
  const [current, setCurrent] = useState(0);
  const still = useReducedMotion();
  const feature = features[current];

  return (
    <Section id="funcoes" className="border-t border-line">
      <Reveal>
        <Heading title="Seu trabalho, em abas.">
          A árvore mostra o que cada programa faz. Um clique leva você até ele.
        </Heading>
      </Reveal>

      <div className="mt-14 grid items-center gap-10 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <div role="tablist" aria-label="Funções" className="grid gap-2">
          {features.map((item, i) => (
            <button
              key={item.name}
              role="tab"
              aria-selected={i === current}
              onClick={() => setCurrent(i)}
              className={cn(
                "rounded-xl border p-5 text-left transition-colors focus-visible:outline-2 focus-visible:outline-neon",
                i === current ? "border-line-strong bg-surface" : "border-transparent hover:bg-surface/60"
              )}
            >
              <span className={cn("flex items-center gap-2.5 text-[17px] font-medium", i !== current && "text-dim")}>
                <item.icon className="size-4" />
                {item.name}
              </span>
              {i === current && <p className="mt-2 text-[15px] leading-relaxed text-dim">{item.text}</p>}
            </button>
          ))}
        </div>

        <div className="rounded-2xl border border-line bg-surface p-2">
          <AnimatePresence mode="wait">
            <motion.img
              key={feature.image}
              src={asset(feature.image)}
              alt={feature.name}
              initial={still ? false : { opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={still ? undefined : { opacity: 0 }}
              transition={{ duration: 0.2 }}
              className={cn("aspect-[4/3] w-full rounded-xl bg-[#130b1e]", feature.fit === "cover" ? "object-cover object-left-top" : "object-contain")}
            />
          </AnimatePresence>
        </div>
      </div>
    </Section>
  );
}

/* ---------- the shortcuts, as a grid ---------- */

const shortcuts = [
  [BellRing, "O Claude avisa", "", "Quando ele termina ou espera uma resposta, a árvore marca a aba e o Windows mostra uma notificação. Um clique nela abre a aba."],
  [SkipForward, "A próxima que espera você", "Ctrl+Shift+A", "Vai direto para a aba com aviso: primeiro as que esperam uma resposta, depois as que terminaram."],
  [Command, "Paleta de comandos", "Ctrl+Shift+P", "Digite parte do nome e vá para uma aba, um workspace ou uma ação."],
  [Search, "Busca", "Ctrl+Shift+F", "Acha um texto na tela e no que já subiu, e passa de um resultado para o outro."],
  [Undo2, "Reabrir a aba fechada", "Ctrl+Shift+Z", "Ela volta com as filhas, na mesma pasta e na mesma conversa do Claude."],
  [FileCode, "Do erro para o código", "Ctrl+clique", "Clique em src/app.rs:120 e o VS Code abre o arquivo nessa linha, no Windows e no WSL."],
] as const;

export function Shortcuts() {
  return (
    <Section id="atalhos" className="border-t border-line">
      <Reveal>
        <Heading title="Menos procura, mais trabalho.">Com muitas abas abertas, o lkterm diz qual precisa de você e leva até ela.</Heading>
      </Reveal>
      <div className="mt-14 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {shortcuts.map(([Icon, title, keys, text]) => (
          <Reveal key={title} className="rounded-2xl border border-line bg-surface p-6">
            <div className="flex flex-wrap items-center gap-2.5 text-[15px] font-medium">
              <Icon className="size-4 text-dim" />
              {title}
              {keys && <kbd className="ml-auto rounded border border-line-strong px-1.5 py-0.5 font-mono text-xs font-normal text-dim">{keys}</kbd>}
            </div>
            <p className="mt-3 text-[15px] leading-relaxed text-dim">{text}</p>
          </Reveal>
        ))}
      </div>
    </Section>
  );
}

/* ---------- workspaces ---------- */

const restored = [
  ["●", "text-term-violet", 0, "api", "~/projetos/api"],
  ["z", "text-dim", 1, "revisor", "claude --resume"],
  ["●", "text-term-purple", 0, "web", String.raw`C:\web`],
] as const;

export function Workspaces() {
  return (
    <Section id="workspaces" className="border-t border-line">
      <div className="grid items-center gap-14 lg:grid-cols-2">
        <Reveal>
          <h2 className="text-[clamp(32px,5vw,52px)] leading-[1.05] font-semibold tracking-[-0.03em]">
            Feche a janela. As abas esperam.
          </h2>
          <p className="mt-5 text-lg leading-relaxed text-dim">
            Um workspace é um conjunto de abas com nome. A janela salva as abas a cada mudança. Abra de novo e tudo volta: a árvore, as divisões, a pasta
            de cada terminal e a conversa de cada Claude.
          </p>
          <ol className="mt-8 grid gap-5">
            {[
              ["Dê um nome", "Clique em “abas”, no alto da árvore, e escolha Salvar abas como workspace."],
              ["Escolha a conta", "Cada workspace pode ter a sua conta do Claude Code. As abas novas usam essa conta."],
              ["Abra de novo", "Cada Claude volta dormindo e acorda na mesma conversa quando você abre a aba."],
            ].map(([title, text], i) => (
              <li key={title} className="grid grid-cols-[32px_minmax(0,1fr)] gap-4">
                <span className="flex size-8 items-center justify-center rounded-full border border-line-strong font-mono text-sm">{i + 1}</span>
                <p className="text-[15px] leading-relaxed text-dim">
                  <span className="text-fg">{title}.</span> {text}
                </p>
              </li>
            ))}
          </ol>
        </Reveal>

        <Reveal>
          <div className="rounded-2xl border border-line bg-[radial-gradient(500px_260px_at_30%_0%,rgba(194,0,251,0.12),transparent_70%)] bg-surface p-6 font-mono text-[13px] sm:p-8">
            <span className="inline-flex items-center gap-1.5 rounded bg-term-hover px-2 py-1">
              pessoal <span className="text-dim">▾</span>
            </span>
            <div className="mt-2 w-full max-w-[290px] rounded-lg border border-term-line bg-term-bar p-1 shadow-2xl shadow-black/60">
              {["estudos", "pessoal", "trabalho"].map((name) => (
                <div key={name} className={cn("flex rounded px-3 py-1.5", name === "pessoal" && "bg-term-active")}>
                  {name}
                  {name === "pessoal" && <span className="ml-auto text-dim">atual</span>}
                </div>
              ))}
              <div className="mx-1 my-1 border-t border-term-line" />
              <div className="px-3 py-1.5">Novo workspace…</div>
              <div className="flex px-3 py-1.5">
                Conta do Claude…<span className="ml-auto text-dim">pessoal</span>
              </div>
            </div>
            <div className="mt-7 grid gap-1.5">
              {restored.map(([sign, color, depth, name, where]) => (
                <div key={name} className="flex gap-2 whitespace-nowrap" style={{ paddingLeft: depth * 16 }}>
                  <span className={color}>{sign}</span>
                  {name}
                  <span className="truncate text-dim">{where}</span>
                </div>
              ))}
            </div>
            <p className="mt-6 font-sans text-sm leading-relaxed text-dim">
              O terminal informa a pasta pela sequência OSC 7. O{" "}
              <a href={links.setup} className="text-fg underline decoration-line-strong underline-offset-4 hover:decoration-fg">
                manual
              </a>{" "}
              traz as linhas para o zsh, o tmux e o PowerShell.
            </p>
          </div>
        </Reveal>
      </div>
    </Section>
  );
}

/* ---------- Claude Code ---------- */

const copyLabels = { "": "Copiar", ok: "Copiado", fail: "Selecione e copie" };

const snippet = `id=$(lk claude "rode os testes e corrija o que falhar")
lk ask $id                        # mostra o que é novo
lk ask $id "agora faça o commit"  # só a resposta
lk close $id`;

export function Claude() {
  const [copied, setCopied] = useState<"" | "ok" | "fail">("");
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(snippet);
      setCopied("ok");
    } catch {
      setCopied("fail");
    }
    setTimeout(() => setCopied(""), 2000);
  };

  return (
    <Section id="claude" className="border-t border-line">
      <Reveal>
        <Heading title="Feito para o Claude Code.">
          Um Claude abre outro numa aba ao lado. O pai lê só o que importa: o <code className="font-mono text-[0.9em] text-fg">lk ask</code> tira o
          desenho da tela, o eco e o que já foi lido.
        </Heading>
      </Reveal>

      <div className="mt-14 grid gap-6 lg:grid-cols-[minmax(0,7fr)_minmax(0,5fr)]">
        <Reveal className="overflow-hidden rounded-2xl border border-line bg-surface">
          <div className="flex items-center border-b border-line py-2 pr-2 pl-5 text-sm text-dim">
            <span>Um Claude abre outro</span>
            <button
              type="button"
              onClick={copy}
              className="ml-auto inline-flex h-9 items-center gap-1.5 rounded-md px-3 text-[13px] text-dim transition-colors hover:bg-muted hover:text-fg focus-visible:outline-2 focus-visible:outline-neon"
            >
              {copied === "ok" ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
              {copyLabels[copied]}
            </button>
          </div>
          <pre className="overflow-x-auto p-5 font-mono text-[13.5px] leading-[1.8] text-[#e2dfe6]">{snippet}</pre>
        </Reveal>

        <Reveal className="flex flex-col justify-center rounded-2xl border border-line bg-surface p-6 sm:p-8">
          <div className="flex items-center gap-2.5 text-[15px] font-medium">
            <MoonStar className="size-4 text-dim" />
            Um Claude parado dorme
          </div>
          <p className="mt-2 text-[15px] leading-relaxed text-dim">
            Fora da tela e sem uso, a aba fecha o Claude e guarda o texto. Ao abrir a aba, ele volta na mesma conversa.
          </p>
          <div className="mt-7 grid gap-3 text-sm">
            {[
              ["Acordado", 100, "~200 MB"],
              ["Dormindo", 0, "0 MB"],
            ].map(([label, width, value]) => (
              <div key={label} className="grid grid-cols-[80px_minmax(0,1fr)_64px] items-center gap-3">
                <span className="text-dim">{label}</span>
                <span className="h-2 overflow-hidden rounded-full bg-muted">
                  <span className="block h-full rounded-full bg-neon" style={{ width: `${width}%` }} />
                </span>
                <span className="text-right font-mono text-dim">{value}</span>
              </div>
            ))}
          </div>
          <p className="mt-4 text-xs text-dim">Memória do programa da aba, aproximada.</p>
        </Reveal>
      </div>
    </Section>
  );
}

/* ---------- comparison ---------- */

type Cell = boolean | string;
const rows: [string, Cell, Cell][] = [
  ["Abas filhas, em árvore", true, "Abas em linha"],
  ["Estado de cada programa na barra", true, "Em parte"],
  ["Um programa abre, lê e fecha abas", "Comando lk", false],
  ["Claude Code em aba filha, com resposta curta", "lk claude e lk ask", false],
  ["Avisa qual Claude precisa de você", true, false],
  ["Claude parado libera a memória", true, false],
  ["Volta as abas, as pastas e as conversas", "Workspaces", "Em parte"],
];

function Value({ cell }: Readonly<{ cell: Cell }>) {
  if (cell === true) return <Check className="mx-auto size-4 text-fg" aria-label="Sim" />;
  if (cell === false) return <Minus className="mx-auto size-4 text-dim" aria-label="Não" />;
  return <span>{cell}</span>;
}

export function Compare() {
  return (
    <Section className="border-t border-line">
      <Reveal>
        <Heading title="Feito para muitas abas ao mesmo tempo." />
      </Reveal>
      <Reveal className="mx-auto mt-12 max-w-4xl overflow-x-auto rounded-2xl border border-line">
        <table className="w-full min-w-[560px] text-left text-[15px]">
          <thead>
            <tr className="border-b border-line text-sm text-dim">
              <th className="p-4 font-normal" />
              <th className="w-[26%] p-4 text-center font-medium text-fg">lkterm</th>
              <th className="w-[26%] p-4 text-center font-normal">Terminal com abas em linha</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(([name, ours, other]) => (
              <tr key={name} className="border-b border-line last:border-0">
                <td className="p-4">{name}</td>
                <td className="bg-surface p-4 text-center">
                  <Value cell={ours} />
                </td>
                <td className="p-4 text-center text-dim">
                  <Value cell={other} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Reveal>
    </Section>
  );
}

/* ---------- questions ---------- */

const questions = [
  ["O lkterm é grátis?", "Sim. A licença é MIT: qualquer pessoa pode copiar, mudar e usar o código como quiser."],
  ["Em qual Windows ele funciona?", "No Windows 10 versão 1809 ou mais novo, e no Windows 11. Só em 64 bits."],
  [
    "Por que o Windows mostra um aviso ao instalar?",
    "O programa não tem assinatura digital. Escolha “Mais informações” e depois “Executar assim mesmo”. O instalador não pede administrador.",
  ],
  ["Preciso instalar uma fonte?", "Sim. O lkterm foi feito para a FiraCode Nerd Font. Instale a fonte no Windows antes de abrir."],
  [
    "Funciona com o WSL?",
    "Sim. Cada distribuição do WSL vira um perfil. Para usar o comando lk num shell do WSL, instale o script lk-wsl.sh. O manual mostra como.",
  ],
  [
    "O Claude perde a conversa quando a aba dorme?",
    "Não. A aba volta com claude --resume, na mesma conversa, na mesma pasta e na mesma conta. Para isso, ponha os hooks do lkterm no Claude Code uma vez.",
  ],
  [
    "Posso arrastar um arquivo para o terminal?",
    String.raw`Sim. Solte o arquivo na janela, e o caminho dele entra na aba em foco: C:\... no PowerShell e /mnt/c/... no WSL, com aspas quando o nome tem espaço. No Claude Code, uma imagem arrastada vira anexo.`,
  ],
  [
    "Como atualizo?",
    "Abra as configurações (Ctrl+,) e clique em Procurar atualização. O lkterm baixa o instalador, confere o SHA-256 e instala. As janelas abertas continuam na versão antiga até você fechar.",
  ],
  [
    "Onde ficam os meus dados?",
    String.raw`Em %APPDATA%\lkterm: as preferências, as contas do Claude e os workspaces. A única conexão do lkterm é a procura de atualização no GitHub, e só quando você pede.`,
  ],
];

export function Questions() {
  const [open, setOpen] = useState<number | null>(0);
  return (
    <Section id="perguntas" className="border-t border-line">
      <Reveal>
        <Heading title="Perguntas frequentes" />
      </Reveal>
      <div className="mx-auto mt-12 max-w-3xl divide-y divide-line border-y border-line">
        {questions.map(([question, answer], i) => (
          <div key={question}>
            <button
              type="button"
              aria-expanded={open === i}
              aria-controls={`resposta-${i}`}
              onClick={() => setOpen(open === i ? null : i)}
              className="flex min-h-14 w-full items-center gap-4 py-4 text-left text-[16px] font-medium focus-visible:outline-2 focus-visible:outline-neon"
            >
              {question}
              <Plus className={cn("ml-auto size-4 flex-none text-dim transition-transform", open === i && "rotate-45")} />
            </button>
            {open === i && (
              <p id={`resposta-${i}`} className="pb-5 text-[15px] leading-relaxed text-dim">
                {answer}
              </p>
            )}
          </div>
        ))}
      </div>
    </Section>
  );
}

/* ---------- download and footer ---------- */

export function GetIt() {
  return (
    <Section className="border-t border-line text-center">
      <Reveal>
        <img src={asset("img/icon.png")} alt="" className="mx-auto size-16" />
        <h2 className="mt-6 text-[clamp(32px,5vw,56px)] leading-[1.05] font-semibold tracking-[-0.03em]">Baixe o lkterm</h2>
        <p className="mx-auto mt-4 max-w-xl text-lg text-dim">
          O instalador não pede administrador. Depois, instale a{" "}
          <a href={links.font} className="text-fg underline decoration-line-strong underline-offset-4 hover:decoration-fg">
            FiraCode Nerd Font
          </a>
          .
        </p>
        <div className="mt-8 flex flex-wrap justify-center gap-3">
          <Button href={links.download}>
            <ArrowDownToLine className="size-4" />
            Baixar para Windows
          </Button>
          <Button href={links.manual} variant="outline">
            Ler o manual
          </Button>
        </div>
      </Reveal>
    </Section>
  );
}

const footer = [
  ["Produto", [["Download", links.download], ["Versões", links.releases], ["Manual", links.manual]]],
  ["Projeto", [["Código", links.repo], ["Problemas e ideias", links.issues], ["Desenvolvimento", links.development]]],
] as const;

export function Footer() {
  return (
    <footer className="border-t border-line px-4 py-14 sm:px-6">
      <div className="mx-auto grid max-w-[1200px] gap-10 sm:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)]">
        <div>
          <span className="flex items-center gap-2 font-mono text-[15px] font-medium">
            <img src={asset("img/icon.png")} alt="" className="size-6" />
            <span>lkterm</span>
          </span>
          <p className="mt-3 max-w-xs text-sm leading-relaxed text-dim">Terminal para Windows com abas em árvore. Feito em Rust com iced.</p>
          <a href={links.repo} className="mt-5 inline-flex items-center gap-2 text-sm text-dim hover:text-fg">
            <FaGithub className="size-4" />
            lkgiovani/lkterm
          </a>
        </div>
        {footer.map(([title, items]) => (
          <div key={title}>
            <p className="text-sm font-medium">{title}</p>
            <ul className="mt-4 grid gap-2.5 text-sm text-dim">
              {items.map(([label, href]) => (
                <li key={label}>
                  <a href={href} className="hover:text-fg">
                    {label}
                  </a>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
      <p className="mx-auto mt-12 max-w-[1200px] text-xs text-dim">
        Licença MIT. O código em vendor/ vem de outros projetos, cada um com a sua licença.
      </p>
    </footer>
  );
}
