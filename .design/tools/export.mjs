// Saves a 1440x900 PNG of every screen in both themes, using an installed Edge or Chrome.
// Usage: node .design/tools/export.mjs [screen file name, e.g. 02-workspace]
import { execFile } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { screens } from "./screens.mjs";

const run = promisify(execFile);
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const browser = [process.env.BROWSER_PATH, "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].find((p) => p && existsSync(p));
if (!browser) throw new Error("No Edge or Chrome found. Set BROWSER_PATH.");

const only = process.argv[2];
const jobs = ["dark", "light"].flatMap((theme) => {
  mkdirSync(join(root, "exports", theme), { recursive: true });
  return screens.filter((s) => !only || s.file === only).map(({ file }) => ({ theme, file }));
});

// Four browsers at a time, each with its own throwaway profile
async function worker() {
  const profile = mkdtempSync(join(tmpdir(), "kitten-export-"));
  try {
    for (let job; (job = jobs.shift()); ) {
      const { theme, file } = job;
      const png = join(root, "exports", theme, `${file}.png`);
      rmSync(png, { force: true });
      // Edge sometimes saves the image and then fails to exit, so a finished file counts as success
      let problem;
      for (let attempt = 0; attempt < 2 && !existsSync(png); attempt++) {
        await run(browser, ["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--window-size=1440,900", "--virtual-time-budget=1500",
          `--user-data-dir=${profile}`, `--screenshot=${png}`, `${pathToFileURL(join(root, "mockups", `${file}.html`))}?theme=${theme}&static`], { timeout: 15000 }).catch((e) => (problem = e));
      }
      if (!existsSync(png)) throw new Error(`No screenshot for ${theme}/${file}`, { cause: problem });
      console.log(`${theme}/${file}.png ${Math.round(statSync(png).size / 1024)} KB`);
    }
  } finally {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  }
}
await Promise.all(Array.from({ length: 4 }, worker));
