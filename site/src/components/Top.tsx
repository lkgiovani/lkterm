import { useState } from "react";
import { ArrowRight, Download } from "lucide-react";
import { FaGithub } from "react-icons/fa";
import { AppWindow } from "@/components/AppWindow";
import { Button } from "@/components/ui";
import { scenes } from "@/data/scenes";
import { asset, links } from "@/data/links";
import { cn } from "@/lib/utils";

const nav = [
  ["Funções", "#funcoes"],
  ["Workspaces", "#workspaces"],
  ["Claude Code", "#claude"],
  ["Perguntas", "#perguntas"],
  ["Manual", links.manual],
];

export function Nav() {
  return (
    <header className="sticky top-0 z-30 border-b border-line bg-bg/80 backdrop-blur-md">
      <div className="mx-auto flex h-14 max-w-[1200px] items-center gap-8 px-4 sm:px-6">
        <a href="#topo" className="flex items-center gap-2 font-mono text-[15px] font-medium">
          <img src={asset("img/icon.png")} alt="" className="size-6" />
          <span>lkterm</span>
        </a>
        <nav className="hidden gap-6 text-sm text-dim md:flex">
          {nav.map(([label, href]) => (
            <a key={label} href={href} className="transition-colors hover:text-fg">
              {label}
            </a>
          ))}
        </nav>
        <div className="ml-auto flex items-center gap-2">
          <a
            href={links.repo}
            aria-label="Código no GitHub"
            className="flex size-9 items-center justify-center rounded-md text-dim transition-colors hover:bg-muted hover:text-fg"
          >
            <FaGithub className="size-[18px]" />
          </a>
          <a
            href={links.download}
            className="inline-flex h-8 items-center gap-1.5 rounded-md bg-fg px-3 text-sm font-medium text-bg hover:bg-white"
          >
            <Download className="size-3.5" />
            Baixar
          </a>
        </div>
      </div>
    </header>
  );
}

export function Hero() {
  const [current, setCurrent] = useState(0);

  return (
    <section id="topo" className="relative px-4 pt-[clamp(56px,8vw,104px)] sm:px-6">
      {/* A soft glow behind the title, in the colour of the icon. */}
      <div className="pointer-events-none absolute inset-x-0 top-0 -z-10 h-[520px] bg-[radial-gradient(600px_280px_at_50%_0%,rgba(219,0,105,0.16),transparent_70%)]" />

      <div className="mx-auto max-w-[1200px] text-center">
        <a
          href={links.alerts}
          className="inline-flex items-center gap-2 rounded-full border border-line-strong bg-surface py-1 pr-3 pl-1 text-[13px] text-dim transition-colors hover:text-fg"
        >
          <span className="rounded-full bg-neon/15 px-2 py-0.5 text-xs font-medium text-neon-soft">Novo</span>
          v0.5: o Windows avisa quando o Claude precisa de você
          <ArrowRight className="size-3.5" />
        </a>

        <h1 className="mx-auto mt-7 max-w-4xl text-[clamp(40px,7vw,76px)] leading-[1.02] font-semibold tracking-[-0.04em]">
          O terminal em árvore para Windows
        </h1>
        <p className="mx-auto mt-6 max-w-2xl text-[clamp(17px,2vw,20px)] leading-relaxed text-dim">
          Cada aba abre abas filhas. Rode o Claude Code numa aba ao lado, leia só a resposta, e deixe o Claude parado dormir para liberar a memória.
        </p>

        <div className="mt-9 flex flex-wrap justify-center gap-3">
          <Button href={links.download}>
            <Download className="size-4" />
            Baixar para Windows
          </Button>
          <Button href={links.repo} variant="outline">
            <FaGithub className="size-4" />
            Ver no GitHub
          </Button>
        </div>
        <p className="mt-4 text-[13px] text-dim">Windows 10 (1809) e 11 · 64 bits · grátis, licença MIT</p>
      </div>

      <div className="mx-auto mt-16 max-w-[1200px]">
        <div role="tablist" aria-label="Cenas da janela" className="mx-auto mb-5 flex w-fit max-w-full gap-1 overflow-x-auto rounded-xl border border-line bg-surface p-1">
          {scenes.map((scene, i) => (
            <button
              key={scene.key}
              role="tab"
              id={`cena-${scene.key}`}
              aria-selected={i === current}
              onClick={() => setCurrent(i)}
              className={cn(
                "h-9 rounded-lg px-3.5 text-[13px] whitespace-nowrap transition-colors focus-visible:outline-2 focus-visible:outline-neon",
                i === current ? "bg-muted text-fg shadow-[inset_0_0_0_1px_var(--color-line-strong)]" : "text-dim hover:text-fg"
              )}
            >
              {scene.label}
            </button>
          ))}
        </div>
        <AppWindow scene={scenes[current]} />
        <p className="mt-3 text-right text-xs text-dim">Desenho da janela, com conteúdo de exemplo.</p>
      </div>
    </section>
  );
}
