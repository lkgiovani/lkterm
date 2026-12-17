// Copies the screenshots of the README and the icon into public/img, so the
// page and the README show the same pictures from one place.
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(site, "..");
const out = join(site, "public", "img");
mkdirSync(out, { recursive: true });

for (const file of readdirSync(join(root, "docs"))) {
  if (file.endsWith(".png")) cpSync(join(root, "docs", file), join(out, file));
}
cpSync(join(root, "assets", "icon.png"), join(out, "icon.png"));
