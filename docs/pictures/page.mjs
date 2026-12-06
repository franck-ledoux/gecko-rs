// Screenshots of the page for the user guide: what gecko.render cannot
// draw — the panels, and the mesh coloured by skewness and aspect ratio.
// docs/pictures.sh runs it with front/'s Playwright after the Lua scripts;
// it serves the page itself with the release gecko, from a folder holding
// the model it opens.
//
//   node docs/pictures/page.mjs     (from the root of gecko-rs)
import { chromium } from "../../front/node_modules/playwright/index.mjs";
import { spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "../..");
const IMG = join(ROOT, "docs/user-guide/img");
const PORT = 8791;

// A folder of its own to serve, with the cylinder in it.
const here = mkdtempSync(join(tmpdir(), "gecko-shots-"));
for (const model of ["cylinder", "plate", "B10"]) {
  copyFileSync(join(ROOT, `crates/gecko-geom/tests/data/${model}.gcad`), join(here, `${model}.gcad`));
}
const SHOWING = join(ROOT, "docs/tutorials/showing");
copyFileSync(join(SHOWING, "quarter_sphere.msh"), join(here, "quarter_sphere.msh"));
const server = spawn(join(ROOT, "target/release/gecko"), ["--no-open", "--port", String(PORT)], {
  cwd: here,
  stdio: "ignore",
});

const LUA = `gecko.load_cad("cylinder.gcad")
gecko.box_geometry{ margin = 0.1 }
for _, z in ipairs({ 0, 2 }) do
  local rim = gecko.closest({ 1, 0, z }).curve
  local four = {}
  for _, node in ipairs(gecko.nodes()) do
    if math.abs(node.pos[3] - z) < 0.5 then four[#four + 1] = node.id end
  end
  gecko.classify_node(four, 1, rim.tag)
end
gecko.mesh{ segments = 10 }`;

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  for (let i = 0; ; i++) {
    try {
      await page.goto(`http://127.0.0.1:${PORT}/`);
      break;
    } catch (e) {
      if (i > 40) throw e;
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  await page.waitForSelector("body[data-ready='1']", { timeout: 30000 });
  // Light, as the guide's pages are by default: D swaps the theme.
  const dark = await page.evaluate(() => {
    const [r, g, b] = getComputedStyle(document.body).backgroundColor.match(/\d+/g).map(Number);
    return r + g + b < 384;
  });
  if (dark) await page.keyboard.press("d");

  // The blocking, from the console, then the console out of the way.
  await page.locator("#console-open").click();
  await page.locator("[data-test=console-out]").filter({ hasText: "ready" }).waitFor();
  await page.locator("[data-test=console-in]").fill(LUA);
  await page.locator("[data-test=console-in]").press("Enter");
  await page.waitForFunction(() => window.__gecko.stats().mesh.nodes > 0);
  await page.locator("#console-open").click();

  // The drawer, every section folded but the mesh's, coloured by quality.
  if (!(await page.evaluate(() => window.__gecko.chrome().drawer))) await page.locator("#display").click();
  await page.evaluate(() => {
    for (const d of document.querySelectorAll("#drawer details[id^=sec-]")) d.open = d.id === "sec-mesh";
  });
  await page.locator("[data-test=mesh-mode]").selectOption("quality");
  await page.evaluate(() => document.activeElement?.blur());
  await page.keyboard.press("f");
  await page.waitForTimeout(800);

  const shot = async (name) => {
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(IMG, `page-${name}.png`) });
  };
  const panel = async (name) => {
    await page.waitForTimeout(300);
    await page.locator("#sec-mesh").screenshot({ path: join(IMG, `panel-${name}.png`) });
  };

  await shot("quality-sj");
  await panel("quality");
  for (const metric of ["skewness", "aspect_ratio"]) {
    await page.locator("[data-test=quality-metric]").selectOption(metric);
    await shot(`quality-${metric.replace("_", "-")}`);
  }
  await page.locator("[data-test=quality-metric]").selectOption("scaled_jacobian");

  // The worst bar's cells alone, the skin all but clear round them.
  // The first bar with anything in it: the worst cells there are.
  await page.locator("[data-test=quality-histogram] .bar:not([disabled])").first().click();
  await shot("quality-bar");
  // And the same bar again lets go of it.
  await page.locator("[data-test=quality-histogram] .bar.picked").click();

  // Every cell below a threshold.
  await page.locator("[data-test=quality-below]").fill("0.5");
  await page.locator("[data-test=quality-show]").check();
  await shot("quality-below");

  // And straight to the worst one.
  await page.locator("[data-test=quality-worst]").click();
  await page.waitForTimeout(1200);
  await shot("quality-worst");

  // --- sheets: docs/user-guide/sheets.md -------------------------------
  // Each scene from nothing, the drawer shut, and one sheet lit by the
  // edge whose middle is nearest a point.
  await page.locator("#display").click();
  const lua = async (source) => {
    await page.locator("#console-open").click();
    await page.locator("[data-test=console-in]").fill(source);
    await page.locator("[data-test=console-in]").press("Enter");
    await page.waitForTimeout(600);
    await page.locator("#console-open").click();
  };
  const GRID = `local function grid(nx, ny, nz)
    for i = 0, nx - 1 do for j = 0, ny - 1 do for k = 0, nz - 1 do
      gecko.create_cube{ origin = { i, j, k }, size = 1 }
    end end end
    local seen, both = {}, {}
    for _, f in ipairs(gecko.faces()) do
      local key = string.format("%.4f/%.4f/%.4f", f.center[1], f.center[2], f.center[3])
      if seen[key] then both[#both + 1] = { seen[key], f.id } else seen[key] = f.id end
    end
    for _, p in ipairs(both) do gecko.glue_faces(p[1], p[2]) end
  end
  `;
  const sheetShot = async (name, source, at, look) => {
    await lua(`gecko.reset()\n${GRID}\n${source}`);
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("f");
    if (look) await page.keyboard.press(look);
    await page.waitForTimeout(600);
    const edge = await page.evaluate((p) => {
      const b = window.__gecko.query("blocking");
      const pos = new Map(b.nodes.map((n) => [n.id, n.pos]));
      let best = null, d = Infinity;
      for (const e of b.edges) {
        const [a, c] = e.nodes.map((n) => pos.get(n));
        const m = [0, 1, 2].map((k) => (a[k] + c[k]) / 2);
        const dd = m.reduce((s, x, k) => s + (x - p[k]) ** 2, 0);
        if (dd < d) { best = e.id; d = dd; }
      }
      return best;
    }, at);
    await page.evaluate((e) => window.__gecko.pickEdgeByName(e), edge);
    await page.waitForTimeout(600);
    await page.screenshot({ path: join(IMG, `page-${name}.png`), clip: { x: 240, y: 70, width: 800, height: 660 } });
  };
  await sheetShot("sheet-cube", "gecko.create_cube{ origin = { 0, 0, 0 }, size = 1 }", [0, 0, 0.5]);
  await sheetShot("sheet-two-seam", "grid(2, 1, 1)", [1, 0, 0.5]);
  await sheetShot("sheet-two-across", "grid(2, 1, 1)", [0.5, 0, 0]);
  await sheetShot("sheet-grid", "grid(3, 3, 3)", [1.5, 0, 0]);
  await sheetShot(
    "sheet-ring",
    `grid(3, 3, 1)
    for _, f in ipairs(gecko.faces()) do
      if math.abs(f.center[1] - 1.5) < 1e-6 and math.abs(f.center[2] - 1.5) < 1e-6 and f.center[3] > 0.99 then
        gecko.pillow_chord(f.id, f.block)
        break
      end
    end`,
    [1.25, 1.25, 1],
    "z",
  );

  // --- faces on their own: docs/user-guide/faces.md --------------------
  // Each from a fresh page, for the default slanted camera; the geometry's
  // surfaces hidden, so that the faces laid on them read.
  const facesShot = async (name, source, look, surfaces = false) => {
    await page.reload();
    await page.waitForSelector("body[data-ready='1']", { timeout: 30000 });
    if (await page.evaluate(() => window.__gecko.chrome().drawer)) await page.locator("#display").click();
    await lua(`gecko.reset()\n${source}`);
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("Escape");
    const shown = await page.evaluate(() => window.__gecko.prefs().surfaces.visible);
    if (shown !== surfaces) await page.keyboard.press("4");
    await page.keyboard.press("f");
    if (look) await page.keyboard.press(look);
    await page.waitForTimeout(800);
    await page.screenshot({ path: join(IMG, `page-${name}.png`), clip: { x: 240, y: 70, width: 800, height: 660 } });
  };
  await facesShot("faces-quad", `gecko.load_cad("B10.gcad")\ngecko.face_on_surface(2)`, null, true);
  const RING = `gecko.load_cad("plate.gcad")
  local r = math.sqrt(0.5)
  local out = { {-2,-2,1}, {2,-2,1}, {2,2,1}, {-2,2,1} }
  local inn = { {-r,-r,1}, {r,-r,1}, {r,r,1}, {-r,r,1} }
  for i = 1, 4 do
    local j = i % 4 + 1
    gecko.add_face({ out[i], out[j], inn[j], inn[i] })
  end
  gecko.classify()`;
  const CUT = `${RING}
  local b = gecko.blocking(); local pos = {}
  for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
  for _, e in ipairs(b.edges) do
    local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
    if math.abs(math.sqrt(p[1]^2+p[2]^2) - math.sqrt(q[1]^2+q[2]^2)) > 0.5 then
      gecko.split_sheet(e.id, 0.5) break
    end
  end`;
  await facesShot("faces-ring", RING, "z");
  await facesShot("faces-cut", CUT, "z");
  await facesShot("faces-raised", `${CUT}
  gecko.extrude_patch(gecko.faces()[1].id, -1)
  gecko.classify()`);

  // --- a sheet and a chord shown: docs/user-guide/sheets.md -------------
  await facesShot(
    "show",
    `${GRID}
    grid(3, 3, 3)
    local b = gecko.blocking(); local pos = {}
    for _, n in ipairs(b.nodes) do pos[n.id] = n.pos end
    local edge
    for _, e in ipairs(b.edges) do
      local p, q = pos[e.nodes[1]], pos[e.nodes[2]]
      if math.abs(p[3] - q[3]) > 0.5 and p[1] == 1 and p[2] == 0 and math.min(p[3], q[3]) == 1 then edge = e.id end
    end
    gecko.show_sheet(edge, { mode = "dual" })
    for _, f in ipairs(gecko.faces()) do
      if f.center[1] == 0 and f.center[2] == 1.5 and f.center[3] == 1.5 then
        gecko.show_chord(f.id, f.block, { mode = { "primal", "dual" }, color = "blue", add = true })
      end
    end`,
  );

  // --- the display tutorial, in the page: docs/tutorials/showing --------
  {
    await page.reload();
    await page.waitForSelector("body[data-ready='1']", { timeout: 30000 });
    if (await page.evaluate(() => window.__gecko.chrome().drawer)) await page.locator("#display").click();
    await lua(readFileSync(join(SHOWING, "blocking.lua"), "utf8"));
    await page.waitForFunction(() => window.__gecko.stats().blocks === 20);
    await lua(`gecko.show_sheet(17664, { mode = "dual", color = "orange" })
      gecko.show_chord(8448, 258, { mode = { "primal", "dual" }, color = "blue", add = true })`);
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("Escape");
    if (await page.evaluate(() => window.__gecko.prefs().surfaces.visible)) await page.keyboard.press("4");
    await page.keyboard.press("f");
    await page.waitForTimeout(800);
    await page.screenshot({ path: join(SHOWING, "page.png"), clip: { x: 240, y: 70, width: 800, height: 660 } });
  }
} finally {
  await browser.close();
  server.kill();
}
console.log("page shots in docs/user-guide/img/");
