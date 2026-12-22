// What the drawn window of lkterm shows in each scene. The text is an
// example; the marks, menus and notes are the ones of the real app.

export type Mark = "active" | "run" | "unread" | "done" | "fail" | "sleep";

export type TabRow = {
  id: number;
  title: string;
  depth?: number;
  mark: Mark;
  split?: boolean;
};

/** One piece of a line: the text and its colour class. */
export type Piece = [string, string?];
export type Line = string | Piece[];

/** What one tab shows. `tab` is its id in the tree. */
export type Pane = { tab: number; lines: Line[]; focus?: boolean };

export type Scene = {
  key: string;
  label: string;
  /** The name at the top of the tree. */
  workspace: string;
  title: string;
  tabs: TabRow[];
  active: number;
  panes: Pane[];
  /** The menu of the workspaces is open over the tree. */
  menu?: boolean;
  /** The tab on screen sleeps. */
  asleep?: boolean;
};

const Y = "text-term-yellow";
const D = "text-dim";
const P = "text-neon-soft";
const G = "text-term-green";
const R = "text-term-red";

const prompt = (dir: string, command: Piece[]): Piece[] => [[`PS ${dir}> `], ...command];

const tree: TabRow[] = [
  { id: 1, title: "api", mark: "active" },
  { id: 2, title: "testes", depth: 1, mark: "done" },
  { id: 3, title: "logs", depth: 1, mark: "unread" },
  { id: 4, title: "web", mark: "run", split: true },
  { id: 5, title: "build", depth: 1, mark: "fail", split: true },
  { id: 6, title: "notas", mark: "run" },
];

/** The marks that change when "web" is the tab on screen. */
const splitMarks: Partial<Record<number, Mark>> = { 1: "run", 4: "active" };

export const scenes: Scene[] = [
  {
    key: "arvore",
    label: "Abas em árvore",
    workspace: "abas",
    title: "api — lkterm",
    tabs: tree,
    active: 1,
    panes: [
      {
        tab: 1,
        focus: true,
        lines: [
          prompt("api", [["lk", Y], [" spawn --title testes -- cargo test"]]),
          "2",
          prompt("api", [["lk", Y], [" spawn --title logs -- tail -f app.log"]]),
          "3",
          prompt("api", [["lk", Y], [" list"]]),
          "1 api [running, idle 0s] *",
          "  2 testes [exited 0]",
          "  3 logs [running, idle 0s]",
          "4 web [running, idle 1s]",
          "  5 build [exited 1]",
          "6 notas [running, idle 3s]",
          prompt("api", [["lk", Y], [" read 2 --lines 2"]]),
          [["test result: "], ["ok", G], [". 148 passed; 0 failed"]],
          prompt("api", []),
        ],
      },
    ],
  },
  {
    key: "divisao",
    label: "Tela dividida",
    workspace: "abas",
    title: "web — lkterm",
    tabs: tree.map((tab) => ({ ...tab, mark: splitMarks[tab.id] ?? tab.mark })),
    active: 4,
    panes: [
      {
        tab: 4,
        focus: true,
        lines: [
          prompt("web", [["npm", Y], [" run dev"]]),
          "",
          [["  VITE ", G], ["v7.3.8  ready in 412 ms"]],
          "",
          [["  ➜  Local:   ", D], ["http://localhost:5173/"]],
          [["  ➜  Network: ", D], ["use --host to expose"]],
          "",
          [["  page reload ", D], ["src/App.tsx"]],
        ],
      },
      {
        tab: 5,
        lines: [
          prompt("build", [["cargo", Y], [" test"]]),
          "running 148 tests",
          "...",
          [["test app::tests::split_resize ... "], ["FAILED", R]],
          "",
          [["test result: "], ["FAILED", R], [". 147 passed; 1 failed"]],
          [["error", R], [": test failed, to rerun pass `--bin lkterm`"]],
          prompt("build", []),
        ],
      },
    ],
  },
  {
    key: "claude",
    label: "Claude em abas filhas",
    workspace: "abas",
    title: "api — lkterm",
    tabs: [
      { id: 1, title: "api", mark: "active", split: true },
      { id: 2, title: "revisor", depth: 1, mark: "unread", split: true },
      { id: 3, title: "testes", depth: 1, mark: "done" },
      { id: 4, title: "web", mark: "run" },
    ],
    active: 1,
    panes: [
      {
        tab: 1,
        focus: true,
        lines: [
          prompt("api", [["lk", Y], [' claude --split right "revise o PR"']]),
          "2",
          prompt("api", [["lk", Y], [" ask 2"]]),
          "Revisei o PR. Dois pontos:",
          "- falta um teste para o pipe fechado",
          "- o erro do pipe se perde no log",
          prompt("api", [["lk", Y], [' ask 2 "corrija os dois"']]),
          "Feito. Os testes passam.",
          prompt("api", []),
        ],
      },
      {
        tab: 2,
        lines: [
          [["> ", D], ["revise o PR"]],
          "",
          [["● ", P], ["Li os 4 arquivos do PR."]],
          "",
          [["● ", P], ["Revisei o PR. Dois pontos:"]],
          "  - falta um teste para o pipe fechado",
          "  - o erro do pipe se perde no log",
          "",
          [["> ", D], ["corrija os dois"]],
          "",
          [["● ", P], ["Feito. Os testes passam."]],
        ],
      },
    ],
  },
  {
    key: "workspaces",
    label: "Workspaces",
    workspace: "pessoal",
    title: "api — pessoal — lkterm",
    tabs: tree,
    active: 1,
    menu: true,
    panes: [
      {
        tab: 1,
        focus: true,
        lines: [
          [["# o workspace guarda as abas a cada mudança", D]],
          prompt("~/projetos/api", [["cd", Y], [" ~/projetos/api"]]),
          prompt("~/projetos/api", [["git", Y], [" status"]]),
          "On branch main",
          "nothing to commit, working tree clean",
          prompt("~/projetos/api", []),
        ],
      },
    ],
  },
  {
    key: "sono",
    label: "Abas que dormem",
    workspace: "pessoal",
    title: "revisor — pessoal — lkterm",
    tabs: [
      { id: 1, title: "api", mark: "run" },
      { id: 2, title: "revisor", depth: 1, mark: "sleep" },
      { id: 3, title: "docs", depth: 1, mark: "sleep" },
      { id: 4, title: "web", mark: "run" },
    ],
    active: 2,
    asleep: true,
    panes: [
      {
        tab: 2,
        focus: true,
        lines: [
          [["> ", D], ["revise o PR"]],
          "",
          [["● ", P], ["Revisei o PR. Dois pontos:"]],
          "  - falta um teste para o pipe fechado",
          "  - o erro do pipe se perde no log",
        ],
      },
    ],
  },
];
