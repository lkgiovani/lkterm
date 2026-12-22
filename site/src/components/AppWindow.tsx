import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import type { Line, Mark, Piece, Scene } from "@/data/scenes";
import { cn, withKeys } from "@/lib/utils";

const marks: Record<Mark, [string, string]> = {
  active: ["●", "text-term-violet"],
  run: ["●", "text-term-purple"],
  unread: ["●", "text-term-green"],
  done: ["✓", "text-term-gray"],
  fail: ["✗", "text-term-red"],
  sleep: ["z", "text-dim"],
};

function SplitSign() {
  return (
    <span className="ml-auto flex h-2.5 w-3.5 flex-none rounded-[2px] border border-dim/80">
      <span className="mx-auto h-full w-px bg-dim/80" />
    </span>
  );
}

const lineText = (line: Line) => (typeof line === "string" ? line : line.map(([text]) => text).join(""));

function TextLine({ line, cursor }: Readonly<{ line: Line; cursor?: boolean }>) {
  const pieces: Piece[] = typeof line === "string" ? [[line]] : line;
  return (
    <div className="min-h-[1.6em]">
      {withKeys(pieces, ([text]) => text).map(([key, [text, color]]) => (
        <span key={key} className={color}>
          {text}
        </span>
      ))}
      {cursor && <span className="inline-block h-[15px] w-2 translate-y-[3px] bg-fg" />}
    </div>
  );
}

function WorkspaceMenu() {
  const items: [string, string?][] = [["estudos"], ["pessoal", "atual"], ["trabalho"]];
  return (
    <div className="absolute top-9 left-1.5 z-10 w-[calc(100%-12px)] text-[12px] rounded-md border border-term-line bg-term-bar p-1 shadow-2xl shadow-black/60">
      {items.map(([name, note]) => (
        <div key={name} className={cn("flex rounded px-2.5 py-1.5", note && "bg-term-active")}>
          {name}
          {note && <span className="ml-auto text-dim">{note}</span>}
        </div>
      ))}
      <div className="mx-1 my-1 border-t border-term-line" />
      <div className="px-2.5 py-1.5">Novo workspace…</div>
      <div className="flex px-2.5 py-1.5">
        Conta do Claude…
      </div>
    </div>
  );
}

/** The window of lkterm, drawn: the tree at the left, the panes at the right. */
export function AppWindow({ scene }: Readonly<{ scene: Scene }>) {
  const still = useReducedMotion();
  const fade = still
    ? {}
    : { initial: { opacity: 0 }, animate: { opacity: 1 }, exit: { opacity: 0 }, transition: { duration: 0.18 } };

  return (
    <div className="overflow-hidden rounded-xl border border-term-line bg-term font-mono text-[12.5px] leading-[1.6] text-[#e2dfe6] shadow-[0_40px_120px_-20px_rgba(0,0,0,0.9),0_0_0_1px_rgba(194,0,251,0.06)]">
      <div className="flex h-9 items-center gap-2 border-b border-term-line bg-term-bar px-3 text-xs text-dim">
        <span className="size-3 rounded-full bg-[#db0069]" />
        <span className="size-3 rounded-full bg-[#b54fd0]" />
        <span className="size-3 rounded-full bg-[#23d18b]" />
        <span className="ml-3 truncate">{scene.title}</span>
      </div>

      <div className="grid h-[400px] grid-cols-[130px_minmax(0,1fr)] sm:h-[440px] sm:grid-cols-[200px_minmax(0,1fr)]">
        <aside className="relative flex flex-col border-r border-term-line">
          <div className="flex items-center gap-1.5 px-2.5 py-2 text-xs">
            <span className={scene.workspace === "abas" ? "text-dim" : "text-fg"}>{scene.workspace}</span>
            <span className="text-dim">▾</span>
            <span className="ml-auto tracking-[6px] text-dim">+×</span>
          </div>
          {scene.tabs.map((tab) => {
            const [sign, color] = marks[tab.mark];
            return (
              <div
                key={tab.id}
                className={cn("flex items-center gap-2 py-1 pr-2.5 whitespace-nowrap", tab.id === scene.active && "bg-term-active")}
                style={{ paddingLeft: 10 + (tab.depth ?? 0) * 14 }}
              >
                <span className={cn("w-3 text-center", color)}>{sign}</span>
                <span className="text-xs text-dim">{tab.id}</span>
                <span className="truncate">{tab.title}</span>
                {tab.split && <SplitSign />}
              </div>
            );
          })}
          <div className="mt-auto hidden border-t border-term-line px-2.5 py-2 text-xs text-dim sm:flex">
            configurações<span className="ml-auto">Ctrl+,</span>
          </div>
          {scene.menu && <WorkspaceMenu />}
        </aside>

        <AnimatePresence mode="wait">
          <motion.div key={scene.key} {...fade} className="relative flex min-w-0">
            {scene.panes.map((pane, i) => (
              <div
                key={pane.tab}
                className={cn(
                  "min-w-0 flex-1 overflow-hidden px-3 py-2.5 whitespace-pre",
                  i > 0 && "hidden border-l border-term-line md:block",
                  pane.focus && scene.panes.length > 1 && "shadow-[inset_0_0_0_1px_#c200fb]",
                  scene.asleep && "opacity-45"
                )}
              >
                {withKeys(pane.lines, lineText).map(([key, line], j) => (
                  <TextLine key={key} line={line} cursor={pane.focus && !scene.asleep && j === pane.lines.length - 1} />
                ))}
              </div>
            ))}
            {scene.asleep && (
              <div className="absolute inset-x-4 bottom-6 mx-auto flex max-w-md flex-wrap items-center gap-3 rounded-lg border border-term-line bg-term-bar px-4 py-3 font-sans text-sm shadow-xl shadow-black/50">
                <span className="text-dim">Esta aba está dormindo. O Claude volta na mesma conversa.</span>
                <span className="ml-auto rounded-md border border-term-line bg-term-hover px-3 py-1 text-fg">Acordar</span>
              </div>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}
