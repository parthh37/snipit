// Regenerates src-tauri/icons from the drawings in assets/. Run with `npm run icons`.
//
// The Mac icon has the margin that macOS expects around it, and the menu bar one is a
// template image that macOS colours itself, so both have their own drawing.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const icons = "src-tauri/icons";
const cli = "node_modules/@tauri-apps/cli/tauri.js";
const work = mkdtempSync(join(tmpdir(), "snipit-icons-"));

function generate(drawing, folder, ...options) {
  const out = join(work, folder);
  execFileSync(
    process.execPath,
    [cli, "icon", drawing, "-o", out, ...options],
    {
      stdio: "inherit",
    },
  );
  return out;
}

try {
  const windows = generate("assets/icon.svg", "windows");
  for (const file of readdirSync(windows, { withFileTypes: true })) {
    if (file.isFile())
      copyFileSync(join(windows, file.name), join(icons, file.name));
  }
  copyFileSync(
    join(generate("assets/icon-macos.svg", "mac"), "icon.icns"),
    `${icons}/icon.icns`,
  );
  const menuBar = generate("assets/menu-bar.svg", "menu-bar", "-p", "36");
  copyFileSync(join(menuBar, "36x36.png"), `${icons}/menu-bar.png`);
} finally {
  rmSync(work, { recursive: true });
}
