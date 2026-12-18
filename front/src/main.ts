/**
 * Boot, mode detection, and the test surface.
 *
 * The only thing that differs between the two modes is which `Kernel` gets
 * built here. Everything below this line is written against the interface and
 * has no idea where the kernel is.
 */

import { Engine } from "@babylonjs/core/Engines/engine";
import {
  decodeGeometry,
  decodeMesh,
  decodeNodes,
  decodeView,
  type MeshView,
} from "./decode";
import type {
  Cells,
  Fidelity,
  Metric,
  Quality,
  Reply,
  Stats,
  SymmetryPlane,
} from "./kernel";
import { initKernel, WasmKernel } from "./kernel-wasm";
import {
  Viewer,
  type ControlHandle,
  type Group,
  type Pick,
  type Target,
} from "./viewer";
import {
  DEFAULTS,
  isLight,
  loadPrefs,
  savePrefs,
  MAX_BOX_MARGIN,
  MAX_EDGE_WIDTH,
  MAX_HALO_SIZE,
  MAX_HISTORY,
  MAX_NODE_SIZE,
  MAX_SEGMENTS,
  MAX_SMOOTH_ROUNDS,
  MAX_MERGE_ANGLE,
  MAX_SNAP,
  PRESETS,
  SHOT_SCALES,
  SWATCHES,
  type Theme,
} from "./theme";
import { colorForId, FAMILY } from "./palette";

/** The colors the control nets are drawn in, one a kind of cell. */
const NET_COLORS = { edges: "#ffb000", faces: "#36c9c6", blocks: "#d86bff" };
import { actionFor, helpRows, type Action } from "./shortcuts";

/** How long one slice of a smoothing of the mesh should hold the page, in
 *  milliseconds: short enough for the page to stay smooth to orbit. */
const SLICE_MS = 40;

/**
 * Let the page have a turn: paint, take a key, move the camera.
 *
 * A message to itself rather than a frame or a timer: a tab out of sight
 * gets a frame a second at most and its timers stretched to match, and a
 * smoothing left running behind another tab would crawl. A message is
 * answered as soon as the page has nothing else to do.
 */
function yieldToPage(): Promise<void> {
  return new Promise((done) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = () => done();
    channel.port2.postMessage(null);
  });
}
import { capture, fileName, save, saveBlob, shotName } from "./capture";
import { Interpreter, type Answer } from "./lua";
import * as files from "./files";
import { qualityColor, type Coloring } from "./surface";
import {
  GEOM_GROUPS,
  nameComposites,
  spotName,
  type GeomGroup,
  type Spot,
} from "./geometry";
import type { Axis } from "./axes";
import {
  calledHere,
  commonPrefix,
  completionChunk,
  described,
  wordAt,
  type Described,
} from "./completion";
import "./style.css";

const $ = <T extends HTMLElement>(id: string) =>
  document.getElementById(id) as T;

/** Where to put the next cube, so successive ones stand side by side.
 *  Placement is the interface's business; the kernel takes an origin. */
function nextOrigin(blocks: number): [number, number, number] {
  return [blocks * 1.5, 0, 0];
}

async function boot() {
  // The one thing that has to be waited for: the kernel's own wasm.
  // Everything after it is in this tab and answers at once.
  await initKernel();
  const kernel = new WasmKernel();

  const canvas = $<HTMLCanvasElement>("view");
  const engine = new Engine(
    canvas,
    true,
    { preserveDrawingBuffer: true },
    true,
  );
  const viewer = new Viewer(engine);
  viewer.attachTo(canvas);

  let message = "";
  /** The components that are patches, as the last redraw found them. */
  let patchIds = new Set<number>();
  /** The cells in no group at all, under a name no group can have. */
  const UNGROUPED = "";
  /** Hidden too: the entities of the geometry in no group. No group can be
   *  called this, names being trimmed. */
  const UNGROUPED_GEOMETRY = " geometry";
  const isPatch = (pick: { block: number }) => patchIds.has(pick.block);
  let revision = 0;
  /** The geometry this tab has drawn. Compared with the kernel's, which is
   *  how a load made from the Python console reaches a browser that never
   *  asked for one. Starts below zero so the first refresh fetches. */
  let geometryDrawn = -1;
  /** And the mesh this tab has drawn, on the same terms. */
  let meshDrawn = -1;
  /** The generation of the sheets and chords shown last drawn. */
  let overlaysDrawn = -1;
  /** The rebasing origin those two were drawn relative to.
   *
   *  Everything in the scene is sent rebased on one origin, and that origin
   *  can move: a model that has walked away from it has to be re-centerd,
   *  or f32 coordinates lose their precision. When it moves, the geometry
   *  and the mesh have to be fetched again even though **neither has
   *  changed** — the numbers in the buffers this tab is holding are
   *  relative to where the middle of the scene used to be. */
  let originDrawn: readonly [number, number, number] | null = null;

  // --- how it looks: viewer state, never the kernel's ---------------------
  const prefs = loadPrefs();
  /** Which groups are not being looked at. Kept in the preferences by
   *  name, and here as a set because every cell is tested against it. */
  const hiddenGroups = new Set<string>(prefs.hiddenGroups);
  viewer.applyPrefs(prefs);
  viewer.axes.setVisible(prefs.axes);
  /** The split, in the three places that have to agree about it. */
  function showQuad() {
    viewer.setQuad(prefs.quad);
    document.body.classList.toggle("quad", prefs.quad);
    $("quad").setAttribute("aria-pressed", String(prefs.quad));
  }
  showQuad();

  /** One path for every control: change `prefs`, hand the lot to the viewer,
   *  remember it. Nothing reaches the scene any other way. */
  function redraw() {
    viewer.applyPrefs(prefs);
    drawDigests();
    savePrefs(prefs);
  }

  /**
   * Every folded group's line, back in step with what it stands for.
   *
   * Here rather than in each control, and run wherever anything changes:
   * seven spans is nothing, and a line that says `uniform · 35%` about a
   * group that is now hidden is worse than no line at all.
   */
  function drawDigests() {
    const say = (group: string, html: string) => {
      const span = document.querySelector(`#grp-${group} .digest`);
      if (span) span.outerHTML = html;
    };
    for (const { group } of LAYERS) {
      say(
        group,
        digest(prefs[group].coloring, prefs[group].alpha, prefs[group].visible),
      );
    }
    say("edges", digest(prefs.edges.coloring, undefined, prefs.edges.visible));
    say("nodes", digest(prefs.nodes.coloring, undefined, prefs.nodes.visible));
    for (const group of GEOM_GROUPS) {
      say(
        group,
        digest(prefs[group].coloring, prefs[group].alpha, prefs[group].visible),
      );
    }
    say(
      "mesh",
      digest(prefs.mesh.coloring, prefs.mesh.alpha, prefs.mesh.visible),
    );
  }

  /** The opacity the occlusion took away, to be handed back when it goes
   *  off. Not remembered between sessions: a reload with the occlusion on
   *  has nothing to put back but the default, which is where everyone
   *  started anyway. */
  let translucent: { faces: number; blocks: number } | null = null;

  /**
   * Shade the surfaces by how enclosed they are — and make them opaque.
   *
   * The two go together because one is useless without the other: ambient
   * occlusion shades a surface, and a surface you can see straight through
   * has nothing to shade. Leaving the opacity to the user would mean a
   * switch that visibly does nothing until a second slider is found, which
   * is not a setting anybody would trust. Turning it off hands the
   * transparency back, so the switch is a round trip rather than something
   * done to your settings.
   */
  function setOcclusion(on: boolean) {
    if (on === prefs.ao) return;
    if (on) {
      translucent = { faces: prefs.faces.alpha, blocks: prefs.blocks.alpha };
      prefs.faces.alpha = 1;
      prefs.blocks.alpha = 1;
    } else {
      const was = translucent ?? {
        faces: DEFAULTS.faces.alpha,
        blocks: DEFAULTS.blocks.alpha,
      };
      prefs.faces.alpha = was.faces;
      prefs.blocks.alpha = was.blocks;
      translucent = null;
    }
    prefs.ao = on;
    redraw();
    // The two alpha sliders moved under the user; the drawer has to agree.
    drawLayers();
    $<HTMLInputElement>("show-ao").checked = prefs.ao;
    // Asked for in four views, where it cannot be had: the preference is
    // kept — the faces are opaque and the shading is waiting — rather than
    // refused, because what you asked for is what you will see the moment
    // the window is one view again.
    if (on && prefs.quad) {
      say("faces opaque — the hollows are shaded in a single view");
      return;
    }
    // Asked for and refused: an engine without multiple render targets
    // cannot do it, and saying nothing would leave a ticked box and a flat
    // picture to explain each other.
    if (on && !viewer.occluding) {
      setOcclusion(false);
      say("this browser cannot shade hollows");
      return;
    }
    say(on ? "hollows shaded, faces opaque" : "hollows plain again");
  }

  function setTheme(theme: Theme) {
    prefs.theme = { ...theme };
    redraw();
    applyChrome();
    drawSwatches();
    drawLayers();
    drawGeometryLayers();
    // The legend is the theme, so it changes when the theme does.
    drawHelp();
  }

  /**
   * The faces and blocks controls, generated from this list.
   *
   * Both groups are drawn from the same quadrangles, so they take the same
   * four controls — shown, colored how, how opaque, how shrunk — and only
   * faces have anything extra to say.
   */
  /**
   * The cells' controls, generated from this list.
   *
   * By falling dimension, as the geometry's are: a block, then its faces,
   * then their edges, then the nodes those meet at.
   *
   * `class` is offered where it means something. A block is classified on
   * nothing — a surface mesh has no volumes to classify one on — so it
   * keeps the two colorings it always had.
   */
  const LAYERS: ReadonlyArray<{
    group: Group;
    label: string;
    classified: boolean;
  }> = [
    { group: "blocks", label: "Blocks", classified: false },
    { group: "faces", label: "Faces", classified: true },
  ];

  const slider = (test: string, label: string, min: number, value: number) =>
    `<label class="slider"><span>${label}</span>` +
    `<input type="range" min="${min}" max="1" step="0.01" value="${value}"` +
    ` data-test="${test}" /></label>`;

  /**
   * How a group of cells is colored: one line, one list.
   *
   * A list rather than a row of radios. There are four of them for a cell
   * of the blocking — uniform, id, classification, group — and four
   * radios do not fit across a drawer 246 pixels wide; wrapping them onto
   * a second line made every group of the drawer taller for the sake of
   * one word. A list is one line whatever is in it, and it can hold the
   * long words rather than the short ones.
   */
  const modes = (
    group: string,
    now: Coloring,
    /** `class` is for cells of the **blocking**, which are classified on
     *  the geometry; `group` for cells of the blocking too, since a group
     *  is of blocks. The geometry's own groups and the mesh take
     *  neither: a geometry is the thing a blocking is put on, not part of
     *  it, and a mesh is what the blocking was for. */
    offers: { classified?: boolean; grouped?: boolean; quality?: boolean } = {},
  ) => {
    const one = (value: Coloring, text: string) =>
      `<option value="${value}"${now === value ? " selected" : ""}>${text}</option>`;
    return (
      `<label class="row modes"><span>color</span>` +
      `<select data-test="${group}-mode">` +
      one("uniform", "uniform") +
      one("id", "id") +
      (offers.classified ? one("class", "classification") : "") +
      (offers.grouped ? one("group", "group") : "") +
      (offers.quality ? one("quality", "quality") : "") +
      `</select></label>`
    );
  };

  /** What a folded group says about itself: hidden, or how it is colored
   *  and how far through it you can see. The line that stands for a group
   *  has to answer the question you opened it to ask. */
  const digest = (coloring: Coloring, alpha?: number, visible = true) => {
    if (!visible) return `<span class="digest">hidden</span>`;
    const how = coloring === "class" ? "classification" : coloring;
    const seen = alpha === undefined ? "" : ` · ${Math.round(alpha * 100)}%`;
    return `<span class="digest">${how}${seen}</span>`;
  };

  /**
   * The line a group folds to: its own show box, its name, its digest.
   *
   * `name` groups the folds of one band, so opening one closes the last —
   * which is what keeps the drawer the height of one open group however
   * many groups there are.
   */
  const summary = (
    band: string,
    group: string,
    label: string,
    inside: string,
    show?: boolean,
  ) =>
    `<details class="layer" name="${band}" id="grp-${group}"${
      prefs.panels.includes(`grp-${group}`) ? " open" : ""
    }><summary>` +
    (show === undefined
      ? ""
      : `<label class="check"><input type="checkbox" data-test="${group}-visible"` +
        `${show ? " checked" : ""} /></label>`) +
    `<span class="name">${label}</span>${inside}</summary>`;

  /** Hook up one group's color list. */
  function wireModes(group: string, set: (value: Coloring) => void) {
    const list = $("layers").querySelector<HTMLSelectElement>(
      `[data-test="${group}-mode"]`,
    );
    list?.addEventListener("change", () => {
      set(list.value as Coloring);
      redraw();
    });
  }

  function drawLayers() {
    $("layers").innerHTML =
      LAYERS.map(({ group, label, classified }) => {
        const layer = prefs[group];
        return (
          summary(
            "cells",
            group,
            label,
            digest(layer.coloring, layer.alpha, layer.visible),
            layer.visible,
          ) +
          modes(group, layer.coloring, { classified, grouped: true }) +
          slider(`${group}-alpha`, "opacity", 0, layer.alpha) +
          slider(`${group}-shrink`, "shrink", 0.1, layer.shrink) +
          (group === "faces"
            ? `<label class="check"><input type="checkbox" data-test="faces-internal"` +
              `${prefs.faces.internal ? " checked" : ""} /> internal faces</label>`
            : "") +
          // Closed, and it matters: an unclosed element is not a parse
          // error, it is an element that swallows everything after it.
          `</details>`
        );
      }).join("") +
      summary(
        "cells",
        "edges",
        "Edges",
        digest(prefs.edges.coloring, undefined, prefs.edges.visible),
        prefs.edges.visible,
      ) +
      modes("edges", prefs.edges.coloring, {
        classified: true,
        grouped: true,
      }) +
      slider("edges-shrink", "shrink", 0.1, prefs.edges.shrink) +
      `</details>` +
      summary(
        "cells",
        "nodes",
        "Nodes",
        digest(prefs.nodes.coloring, undefined, prefs.nodes.visible),
        prefs.nodes.visible,
      ) +
      modes("nodes", prefs.nodes.coloring, {
        classified: true,
        grouped: true,
      }) +
      `</details>`;

    for (const { group } of LAYERS) {
      const find = (test: string) =>
        $("layers").querySelector<HTMLInputElement>(`[data-test="${test}"]`)!;
      find(`${group}-visible`).addEventListener("change", (e) => {
        prefs[group].visible = (e.target as HTMLInputElement).checked;
        redraw();
      });
      wireModes(group, (value) => {
        prefs[group].coloring = value;
      });
      find(`${group}-alpha`).addEventListener("input", (e) => {
        prefs[group].alpha = Number((e.target as HTMLInputElement).value);
        redraw();
      });
      find(`${group}-shrink`).addEventListener("input", (e) => {
        prefs[group].shrink = Number((e.target as HTMLInputElement).value);
        redraw();
      });
    }
    wireModes("edges", (value) => {
      prefs.edges.coloring = value;
    });
    wireModes("nodes", (value) => {
      prefs.nodes.coloring = value;
    });
    const internal = $("layers").querySelector<HTMLInputElement>(
      '[data-test="faces-internal"]',
    )!;
    internal.addEventListener("change", (e) => {
      prefs.faces.internal = (e.target as HTMLInputElement).checked;
      redraw();
    });
    const edges = $("layers").querySelector<HTMLInputElement>(
      '[data-test="edges-shrink"]',
    )!;
    edges.addEventListener("input", (e) => {
      prefs.edges.shrink = Number((e.target as HTMLInputElement).value);
      redraw();
    });
    const wire = $("layers").querySelector<HTMLInputElement>(
      '[data-test="edges-visible"]',
    )!;
    wire.addEventListener("change", (e) => {
      prefs.edges.visible = (e.target as HTMLInputElement).checked;
      redraw();
    });
    const handles = $("layers").querySelector<HTMLInputElement>(
      '[data-test="nodes-visible"]',
    )!;
    handles.addEventListener("change", (e) => {
      prefs.nodes.visible = (e.target as HTMLInputElement).checked;
      redraw();
    });
    keepFolds("layers");
  }
  drawLayers();

  /**
   * The geometry's three groups, generated the same way.
   *
   * The same three controls each — shown, colored how, how opaque — and
   * deliberately no shrink: a geometry is not a decomposition you can
   * explode, its surfaces meet along the very curves also on screen.
   */
  function drawGeometryLayers() {
    $("geometry").innerHTML = GEOM_GROUPS.map((group) => {
      const layer = prefs[group];
      return (
        summary(
          "geometry",
          group,
          group,
          digest(layer.coloring, layer.alpha, layer.visible),
          layer.visible,
        ) +
        modes(group, layer.coloring) +
        slider(`${group}-alpha`, "opacity", 0, layer.alpha) +
        `</details>`
      );
    }).join("");

    for (const group of GEOM_GROUPS) {
      const find = (test: string) =>
        $("geometry").querySelector<HTMLInputElement>(`[data-test="${test}"]`)!;
      find(`${group}-visible`).addEventListener("change", (e) => {
        prefs[group].visible = (e.target as HTMLInputElement).checked;
        redraw();
      });
      const list = $("geometry").querySelector<HTMLSelectElement>(
        `[data-test="${group}-mode"]`,
      )!;
      list.addEventListener("change", () => {
        prefs[group].coloring = list.value as Coloring;
        redraw();
      });
      find(`${group}-alpha`).addEventListener("input", (e) => {
        prefs[group].alpha = Number((e.target as HTMLInputElement).value);
        redraw();
      });
    }
    keepFolds("geometry");
  }
  drawGeometryLayers();

  /**
   * The groups of blocks: one row each, and what can be done to them.
   *
   * The rows come from the **kernel**, which holds the groups; what is
   * kept here is only which of them are being looked at, since that is a
   * question about this window and not about the model.
   *
   * A row is a show box, the group's name — editable in place, because
   * renaming is the one thing anybody does to a group twice — how many
   * blocks are in it, and three buttons: put the selected blocks in, take
   * them out, and drop the group. `written` says whether it reaches the
   * mesh, which is a property of the group and so lives on its row.
   */
  function drawGroups() {
    const all = kernel.groups();
    const ungrouped =
      `<label class="check"><input type="checkbox" data-test="ungrouped-visible"` +
      `${hiddenGroups.has(UNGROUPED) ? "" : " checked"} /> blocks in no group</label>` +
      `<label class="check"><input type="checkbox" data-test="ungrouped-geometry-visible"` +
      `${hiddenGroups.has(UNGROUPED_GEOMETRY) ? "" : " checked"} /> geometry in no group</label>`;
    $("groups").innerHTML =
      (all.length === 0
        ? `<p class="aside">No groups yet. Select faces — each click names its block —` +
          ` or surfaces, curves and corners of the geometry, and make one below.</p>`
        : all
            .map((g) => {
              const shown = !hiddenGroups.has(g.name);
              return (
                `<div class="group" data-group="${escaped(g.name)}">` +
                `<div class="top">` +
                `<label class="check"><input type="checkbox" data-test="group-shown"` +
                `${shown ? " checked" : ""} title="draw this group" /></label>` +
                `<i class="swatch" style="background:${colorForId(g.bit, FAMILY.groups)}"></i>` +
                `<input class="group-name" data-test="group-name" value="${escaped(g.name)}" />` +
                `<button data-test="group-add" title="put the selected blocks, and entities of the geometry, in">+</button>` +
                `<button data-test="group-take" title="take the selected blocks, and entities of the geometry, out">−</button>` +
                `<button data-test="group-drop" title="forget this group">×</button>` +
                `</div>` +
                // What the row could not say in a line of boxes: how many
                // blocks, and whether the group is part of the model or a
                // way of looking at it.
                `<div class="note">` +
                `<span data-test="group-blocks">${g.blocks}</span> block${
                  g.blocks === 1 ? "" : "s"
                }` +
                (g.entities?.length
                  ? `, <span data-test="group-entities">${g.entities.length}</span> of the geometry`
                  : "") +
                `<label class="check"><input type="checkbox" data-test="group-written"` +
                `${g.written ? " checked" : ""} /> in the mesh</label>` +
                `</div>` +
                `</div>`
              );
            })
            .join("")) +
      ungrouped +
      `<div class="row new-group">` +
      `<input id="group-new" data-test="group-new" placeholder="new group" />` +
      `<button id="group-make" data-test="group-make">from selection</button>` +
      `</div>`;

    for (const row of $("groups").querySelectorAll<HTMLElement>(".group")) {
      const name = row.dataset.group ?? "";
      const find = (test: string) =>
        row.querySelector<HTMLInputElement>(`[data-test="${test}"]`)!;
      find("group-shown").addEventListener("change", (e) => {
        const shown = (e.target as HTMLInputElement).checked;
        if (shown) hiddenGroups.delete(name);
        else hiddenGroups.add(name);
        prefs.hiddenGroups = [...hiddenGroups];
        savePrefs(prefs);
        lookAtGroups();
      });
      find("group-name").addEventListener("change", (e) => {
        const to = (e.target as HTMLInputElement).value.trim();
        if (to && to !== name)
          void send({ op: "rename_group", name, to }).then(after);
        else drawGroups();
      });
      find("group-written").addEventListener("change", (e) => {
        // Said by making the group again under its own name: the command
        // is create-or-find, and `written` is one of the things it says.
        // The command says `written` only when somebody did: left out it
        // leaves the flag alone, which is what makes a plain
        // `gecko.group(name, blocks)` safe on a temporary group.
        const written = (e.target as HTMLInputElement).checked;
        void send({ op: "group", name, blocks: [], written }).then(after);
      });
      find("group-add").addEventListener("click", () => {
        void send({
          op: "group",
          name,
          blocks: chosenBlocks(),
          ...chosenEntities(),
        }).then(after);
      });
      find("group-take").addEventListener("click", () => {
        void send({
          op: "ungroup",
          name,
          blocks: chosenBlocks(),
          ...chosenEntities(),
        }).then(after);
      });
      find("group-drop").addEventListener("click", () => {
        void send({ op: "drop_group", name }).then(after);
      });
    }
    $("groups")
      .querySelector<HTMLInputElement>('[data-test="ungrouped-visible"]')!
      .addEventListener("change", (e) => {
        if ((e.target as HTMLInputElement).checked)
          hiddenGroups.delete(UNGROUPED);
        else hiddenGroups.add(UNGROUPED);
        prefs.hiddenGroups = [...hiddenGroups];
        savePrefs(prefs);
        lookAtGroups();
      });
    $("groups")
      .querySelector<HTMLInputElement>(
        '[data-test="ungrouped-geometry-visible"]',
      )!
      .addEventListener("change", (e) => {
        if ((e.target as HTMLInputElement).checked)
          hiddenGroups.delete(UNGROUPED_GEOMETRY);
        else hiddenGroups.add(UNGROUPED_GEOMETRY);
        prefs.hiddenGroups = [...hiddenGroups];
        savePrefs(prefs);
        lookAtGroups();
      });
    $("group-make").addEventListener("click", () => {
      const field = $<HTMLInputElement>("group-new");
      const name = field.value.trim();
      if (!name) {
        say("a group has to be called something — type a name first");
        return;
      }
      field.value = "";
      void send({
        op: "group",
        name,
        blocks: chosenBlocks(),
        ...chosenEntities(),
      }).then(after);
    });
  }

  /** What a command to the groups does afterwards: say how it went, and
   *  draw the rows and the scene again. */
  function after(reply: { message: string }) {
    message = reply.message;
    $("status").textContent = message;
    void refresh();
  }

  /** The blocks of the current selection, by name and without repeats: a
   *  click picks a face **and** the block it was on, and two faces of one
   *  block are one block. */
  function chosenBlocks(): number[] {
    if (viewer.selectedBlocks.length) return viewer.selectedBlocks;
    const seen = new Set<number>(viewer.selection.map((p) => p.block));
    return [...seen].filter((b) => !patchIds.has(b));
  }

  /** The entities of the geometry selected, by kind, for a group. */
  function chosenEntities(): {
    surfaces?: number[];
    curves?: number[];
    corners?: number[];
  } {
    const picked = viewer.geomSelection;
    const of = (dim: number) =>
      picked.filter((s) => s.dim === dim).map((s) => s.tag);
    const out: { surfaces?: number[]; curves?: number[]; corners?: number[] } =
      {};
    if (of(2).length) out.surfaces = of(2);
    if (of(1).length) out.curves = of(1);
    if (of(0).length) out.corners = of(0);
    return out;
  }

  /** Tell the viewer which groups are being looked at. */
  function lookAtGroups() {
    let lo = 0;
    let hi = 0;
    const grouped = new Set<string>();
    const shown = new Set<string>();
    for (const g of kernel.groups()) {
      for (const e of g.entities ?? []) grouped.add(`${e.dim}:${e.tag}`);
      if (hiddenGroups.has(g.name)) continue;
      for (const e of g.entities ?? []) shown.add(`${e.dim}:${e.tag}`);
      if (g.bit < 32) lo |= 1 << g.bit;
      else hi |= 1 << (g.bit - 32);
    }
    viewer.showGeometry(grouped, shown, !hiddenGroups.has(UNGROUPED_GEOMETRY));
    viewer.showGroups(lo >>> 0, hi >>> 0, !hiddenGroups.has(UNGROUPED));
    sayFiltered();
  }

  /**
   * Say on the screen when the group filter is holding something back.
   *
   * Hide the blocks in no group, shut the drawer, and every block you make
   * afterwards is counted and never drawn — the readout says one block and
   * the view stays empty, with the one checkbox that explains it out of
   * sight. A filter that can empty the view has to admit to it.
   *
   * Names that no longer match a group are passed over rather than counted:
   * the set outlives the groups it was written about.
   */
  function sayFiltered() {
    const groups = kernel
      .groups()
      .filter((g) => hiddenGroups.has(g.name)).length;
    const loose = hiddenGroups.has(UNGROUPED);
    const looseGeometry = hiddenGroups.has(UNGROUPED_GEOMETRY);
    const { shown, all } = viewer.filtered;
    if (
      (groups === 0 && !loose && !looseGeometry) ||
      (all === 0 && !looseGeometry)
    ) {
      $("filtered").textContent = "";
      return;
    }
    const what = [
      groups > 0 ? `${groups} group${groups > 1 ? "s" : ""}` : "",
      loose ? "blocks in no group" : "",
      looseGeometry ? "geometry in no group" : "",
    ]
      .filter(Boolean)
      .join(" and ");
    $("filtered").textContent =
      shown === 0
        ? `nothing drawn — the group filter is hiding ${what}`
        : `group filter: ${what} hidden`;
  }

  /** `&` and `"` in a name, which a group may have and markup may not. */
  function escaped(text: string): string {
    return text
      .replace(/&/g, "&amp;")
      .replace(/"/g, "&quot;")
      .replace(/</g, "&lt;");
  }

  /**
   * The mesh's skin, drawn on the same three terms as a geometry group.
   *
   * A band of its own rather than one more cell group: a mesh is not part
   * of the blocking, it is what the blocking was for, and it comes and
   * goes on a clock of its own.
   *
   * Flat inside that band, with no fold of its own. There is exactly one
   * thing in it — a mesh has no groups to tell apart — so the fold was a
   * step to open before reaching three controls, and a heading saying
   * "skin" over the only thing a mesh can be drawn as.
   */
  /** The metric the quality figures are read in; which cells are drawn —
   *  none, those past the threshold, or one bar of the histogram, by its
   *  place; and each metric's own threshold. Kept across redraws of the
   *  drawer, as the drawer's other settings are. */
  let qualityMetric: Metric = "scaled_jacobian";
  /** Which cells the figures are of: the hexahedra of the blocks, or the
   *  quadrangles of the faces that bound no block. Whichever the mesh has
   *  when it has only one kind. */
  let qualityCells: Cells = "hexes";
  let qualityShown: "threshold" | number | null = null;
  const qualityLimit: Record<Metric, number> = {
    scaled_jacobian: 0.3,
    skewness: 0.5,
    aspect_ratio: 3,
  };
  /** The last check against the geometry, the tolerance it used, and
   *  whether what it found missing is drawn. A check is of one mesh: a new
   *  mesh drops it. */
  let fidelity: Fidelity | null = null;
  let fidelityShare = 0.25;
  let fidelityShown = false;
  function drawMeshLayer() {
    const layer = prefs.mesh;
    $("mesh-layer").innerHTML =
      `<label class="check"><input type="checkbox" data-test="mesh-visible"` +
      `${layer.visible ? " checked" : ""} /> show</label>` +
      modes("mesh", layer.coloring, { quality: true }) +
      slider("mesh-alpha", "opacity", 0, layer.alpha) +
      `<div id="mesh-quality" data-test="mesh-quality"></div>`;

    const find = (test: string) =>
      $("mesh-layer").querySelector<HTMLInputElement>(`[data-test="${test}"]`)!;
    find("mesh-visible").addEventListener("change", (e) => {
      prefs.mesh.visible = (e.target as HTMLInputElement).checked;
      redraw();
    });
    const list = $("mesh-layer").querySelector<HTMLSelectElement>(
      '[data-test="mesh-mode"]',
    )!;
    list.addEventListener("change", () => {
      prefs.mesh.coloring = list.value as Coloring;
      redraw();
    });
    find("mesh-alpha").addEventListener("input", (e) => {
      prefs.mesh.alpha = Number((e.target as HTMLInputElement).value);
      redraw();
    });
    // The box was just emptied with the rest of the section.
    refreshQuality(false);
  }
  drawMeshLayer();
  drawGroups();

  /**
   * The mesh's quality, in the mesh section of the drawer, under the metric
   * picked: the worst cell and the mean, a histogram whose bars each draw
   * their own cells when clicked, and the cells past a threshold drawn whole
   * wherever they are — with a way to fly to the worst of them.
   *
   * Asked of the kernel each time a mesh is drawn, not kept: a mesh is
   * replaced whole, and the figures with it.
   */
  /**
   * The check against the geometry, under the quality figures: on demand,
   * since it is a nearest-point search from every node of the skin and
   * every vertex of the geometry.
   */
  /**
   * The soundness of the curved blocks, at a degree above 1: asked for with
   * a button rather than with every refresh, the Jacobian of every block
   * being sampled all through it — a cost that grows as the cube of the
   * degree. Kept until the blocking changes, which `revision` says.
   */
  let curved: {
    revision: number;
    inverted: number;
    min_scaled: number;
    blocks: unknown[];
  } | null = null;
  function curvedBlock(): string {
    const degree = kernel.stats().degree;
    if (degree <= 1) return "";
    if (curved && curved.revision !== revision) curved = null;
    const answer = curved
      ? `<div class="quality-note" data-test="curved-quality">` +
        `${curved.blocks.length} block${curved.blocks.length === 1 ? "" : "s"} of degree ${degree}: ` +
        `worst scaled Jacobian <b>${figure(curved.min_scaled)}</b>` +
        (curved.inverted
          ? ` · <b class="bad">${curved.inverted} inverted</b>`
          : "") +
        `</div>`
      : "";
    return (
      `<button data-test="curved-check">Check the curved blocks</button>` +
      answer
    );
  }

  function fidelityBlock(generation: number): string {
    if (fidelity && fidelity.generation !== generation) {
      fidelity = null;
      viewer.setMissed(null);
    }
    const hasGeometry = kernel.stats().geometry.surfaces !== undefined;
    const head =
      `<div class="fidelity-head">geometry</div>` +
      `<label class="slider"><span>tolerance</span>` +
      `<input type="range" min="0.05" max="1" step="0.05" value="${fidelityShare}"` +
      ` data-test="fidelity-share" /></label>` +
      `<div class="quality-note">× the element size: <b data-test="fidelity-share-value">${fidelityShare.toFixed(2)}</b></div>` +
      `<button data-test="fidelity-check"${hasGeometry ? "" : " disabled"}>` +
      `${fidelity ? "Check again" : "Check against the geometry"}</button>`;
    if (!fidelity) return `<div class="fidelity">${head}</div>`;
    const f = fidelity;
    const missedCurves = f.curves.missed.map((c) => c.tag).join(", ");
    const missedCorners = f.corners.missed.map((c) => c.tag).join(", ");
    const line = (ok: boolean, text: string, test: string) =>
      `<div class="fidelity-line ${ok ? "ok" : "bad"}" data-test="${test}">${text}</div>`;
    return (
      `<div class="fidelity">${head}` +
      line(
        f.skin.beyond === 0,
        `mesh on the geometry: gap ${f.skin.max.toFixed(3)}` +
          (f.skin.beyond ? ` · ${f.skin.beyond} nodes off` : ""),
        "fidelity-skin",
      ) +
      line(
        f.geometry.beyond === 0,
        `geometry on the mesh: gap ${f.geometry.max.toFixed(3)}` +
          (f.geometry.beyond ? ` · ${f.geometry.beyond} points off` : ""),
        "fidelity-geometry",
      ) +
      line(
        !f.curves.missed.length,
        `curves followed: ${f.curves.followed} of ${f.curves.checked}` +
          (missedCurves ? ` · not ${missedCurves}` : ""),
        "fidelity-curves",
      ) +
      line(
        !f.corners.missed.length,
        `corners on a node: ${f.corners.checked - f.corners.missed.length} of ${f.corners.checked}` +
          (missedCorners ? ` · not ${missedCorners}` : ""),
        "fidelity-corners",
      ) +
      (f.worst
        ? `<label class="check"><input type="checkbox" data-test="fidelity-show"` +
          `${fidelityShown ? " checked" : ""} /> show what is missed</label>` +
          `<button data-test="fidelity-worst">Go to the worst gap</button>`
        : "") +
      `</div>`
    );
  }

  /** What is missed, as the viewer draws it, or nothing. */
  function drawMissed() {
    viewer.setMissed(
      fidelity && fidelityShown
        ? {
            segments: fidelity.overlay.segments,
            triangles: fidelity.overlay.triangles,
            corners: fidelity.corners.missed.map((c) => c.at),
            points: fidelity.overlay.points,
          }
        : null,
    );
  }

  function wireFidelity(box: HTMLElement) {
    const find = (test: string) =>
      box.querySelector<HTMLInputElement>(`[data-test="${test}"]`);
    find("fidelity-share")?.addEventListener("input", (e) => {
      fidelityShare = Number((e.target as HTMLInputElement).value);
      box.querySelector('[data-test="fidelity-share-value"]')!.textContent =
        fidelityShare.toFixed(2);
    });
    find("fidelity-check")?.addEventListener("click", () => {
      fidelity = kernel.fidelity(fidelityShare);
      drawMissed();
      refreshQuality(false);
      if (!fidelity) return;
      say(
        fidelity.worst
          ? `the mesh misses the geometry — worst at ${fidelity.worst.what}, ${fidelity.worst.distance.toFixed(3)}`
          : "the mesh follows the geometry",
      );
    });
    find("fidelity-show")?.addEventListener("change", (e) => {
      fidelityShown = (e.target as HTMLInputElement).checked;
      drawMissed();
    });
    find("fidelity-worst")?.addEventListener("click", () => {
      const w = fidelity?.worst;
      if (!w) return;
      viewer.frameOn(w.at, w.size);
      say(`worst gap: ${w.what}, ${w.distance.toFixed(3)}`);
    });
  }

  /** The mesh's skin, colored under the metric picked when it is colored
   *  by quality: the buffer carries the scaled Jacobian, and another
   *  metric's scores replace it. */
  function meshView(): MeshView {
    const view = decodeMesh(kernel.mesh());
    if (qualityMetric !== "scaled_jacobian" && view.blocks.length) {
      view.quality = kernel.skinScores(qualityMetric);
    }
    return view;
  }

  /** The figure a metric reads, as short as it can say it. */
  function figure(v: number): string {
    return v > 1e6 ? "∞" : v.toFixed(2);
  }

  /** What a metric's slider runs over. */
  const QUALITY_RANGE: Record<
    Metric,
    { min: number; max: number; step: number }
  > = {
    scaled_jacobian: { min: 0, max: 1, step: 0.05 },
    skewness: { min: 0, max: 1, step: 0.05 },
    aspect_ratio: { min: 1, max: 10, step: 0.25 },
  };

  /** The range of figures one bar of the histogram holds, open at the two
   *  ends — the kernel's first and last bins run as far as the metric goes. */
  function binRange(q: Quality, i: number): [number, number] {
    const from = i === 0 ? -Infinity : q.bins[i];
    const to = i + 1 < q.bins.length ? q.bins[i + 1] : Infinity;
    return [from, to];
  }

  function refreshQuality(cells = true) {
    const box = document.getElementById("mesh-quality");
    let q = kernel.quality(qualityMetric, qualityCells);
    // A mesh with none of the kind asked for, and some of the other: the
    // other, rather than an empty panel — a surface blocking's mesh is all
    // quadrangles.
    if (q && !q.cells && (q.hexes || q.quads)) {
      qualityCells = q.hexes ? "hexes" : "quads";
      q = kernel.quality(qualityMetric, qualityCells);
    }
    if (!q || !q.cells) {
      if (box) box.innerHTML = "";
      if (cells) viewer.setBadCells(null);
      fidelity = null;
      viewer.setMissed(null);
      return;
    }
    const higher = q.higher_is_better;
    const limit = qualityLimit[qualityMetric];
    // Only when what they are drawn from changed: the drawer is redrawn
    // for every touch of its opacity slider.
    if (cells) {
      const range: [number, number] | null =
        qualityShown === "threshold"
          ? higher
            ? [-Infinity, limit]
            : [limit, Infinity]
          : typeof qualityShown === "number"
            ? binRange(q, qualityShown)
            : null;
      viewer.setBadCells(
        range
          ? decodeMesh(
              kernel.cellsIn(qualityCells, qualityMetric, range[0], range[1]),
            )
          : null,
        qualityCells === "quads" ? 1 : 6,
      );
    }
    if (!box) return;
    const most = Math.max(...q.histogram, 1);
    const last = q.bins.length - 1;
    const bars = q.histogram
      .map((n, i) => {
        const from = q.bins[i];
        const to = q.bins[i + 1];
        // Logarithmic: a good mesh has almost every cell in one end bin,
        // and the handful in the others are what the picture is for.
        const h = n ? 4 + (Math.log(1 + n) / Math.log(1 + most)) * 36 : 0;
        const score =
          qualityMetric === "scaled_jacobian"
            ? from < 0
              ? -1
              : (from + (to ?? 1)) / 2
            : qualityMetric === "skewness"
              ? 1 - (from + (to ?? 1)) / 2
              : 1 / (to === undefined ? from * 1.5 : (from + to) / 2);
        const [r, g, b] = qualityColor(score);
        const rgb = `rgb(${Math.round(r * 255)},${Math.round(g * 255)},${Math.round(b * 255)})`;
        const range =
          qualityMetric === "scaled_jacobian" && i === 0
            ? "inverted"
            : i === last
              ? qualityMetric === "aspect_ratio"
                ? `${from} and over`
                : `${from}–1`
              : `${from}–${to}`;
        const picked = qualityShown === i ? " picked" : "";
        return (
          `<button class="bar${picked}" data-bin="${i}" title="${range}: ${n} cell${n === 1 ? "" : "s"}"` +
          ` style="height:${h}px;background:${rgb}"${n ? "" : " disabled"}></button>`
        );
      })
      .join("");
    const ends =
      qualityMetric === "scaled_jacobian"
        ? ["&lt;0", `${q.bins[5]}`, "1"]
        : qualityMetric === "skewness"
          ? ["0", `${q.bins[5]}`, "1"]
          : ["1", `${q.bins[5]}`, "∞"];
    const shown = qualityShown === null ? 0 : viewer.badCount;
    const inBar =
      typeof qualityShown === "number" ? q.histogram[qualityShown] : 0;
    const what =
      typeof qualityShown === "number"
        ? ` in ${qualityMetric === "scaled_jacobian" && qualityShown === 0 ? "the inverted bar" : `the bar from ${q.bins[qualityShown]}`}` +
          (inBar > shown ? `, the worst ${shown} of ${inBar}` : "")
        : "";
    const options = (
      ["scaled_jacobian", "skewness", "aspect_ratio"] as Metric[]
    )
      .map(
        (m) =>
          `<option value="${m}"${m === qualityMetric ? " selected" : ""}>` +
          `${m === "scaled_jacobian" ? "scaled Jacobian" : m === "skewness" ? "skewness" : "aspect ratio"}</option>`,
      )
      .join("");
    const span = QUALITY_RANGE[qualityMetric];
    // Asked only when there is a choice: a mesh of blocks alone, or of
    // faces alone, has one kind of cell.
    const kinds =
      q.hexes && q.quads
        ? `<label class="slider"><span>cells</span>` +
          `<select data-test="quality-cells">` +
          (["hexes", "quads"] as Cells[])
            .map(
              (c) =>
                `<option value="${c}"${c === qualityCells ? " selected" : ""}>` +
                `${c === "hexes" ? `hexahedra (${q.hexes})` : `quadrangles (${q.quads})`}</option>`,
            )
            .join("") +
          `</select></label>`
        : "";
    box.innerHTML =
      kinds +
      `<label class="slider"><span>metric</span>` +
      `<select data-test="quality-metric">${options}</select></label>` +
      `<div class="quality-head" data-test="quality-summary">` +
      `${q.label}: worst <b>${figure(higher ? q.min : q.max)}</b> · mean ${figure(q.mean)}` +
      (q.inverted ? ` · <b class="bad">${q.inverted} inverted</b>` : "") +
      `</div>` +
      `<div class="histogram" data-test="quality-histogram">${bars}</div>` +
      `<div class="histogram-axis">${ends.map((e) => `<span>${e}</span>`).join("")}</div>` +
      `<label class="check"><input type="checkbox" data-test="quality-show"` +
      `${qualityShown === "threshold" ? " checked" : ""} /> show cells ${higher ? "below" : "at or above"} ` +
      `<b data-test="quality-threshold">${limit.toFixed(2)}</b></label>` +
      `<label class="slider"><span>threshold</span>` +
      `<input type="range" min="${span.min}" max="${span.max}" step="${span.step}" value="${limit}"` +
      ` data-test="quality-below" /></label>` +
      (qualityShown !== null
        ? `<div class="quality-note" data-test="quality-count">${shown} cell${shown === 1 ? "" : "s"} shown${what}</div>`
        : `<div class="quality-note">click a bar to show its cells</div>`) +
      `<button data-test="quality-worst">Go to the worst cell</button>` +
      curvedBlock() +
      fidelityBlock(q.generation);
    const find = (test: string) =>
      box.querySelector<HTMLInputElement>(`[data-test="${test}"]`)!;
    box
      .querySelector<HTMLSelectElement>('[data-test="quality-metric"]')!
      .addEventListener("change", (e) => {
        qualityMetric = (e.target as HTMLSelectElement).value as Metric;
        // A bar of one metric is not a bar of another.
        if (typeof qualityShown === "number") qualityShown = null;
        // The skin carries the metric's scores, for when it is colored
        // by quality — now or later.
        viewer.setMesh(meshView());
        refreshQuality();
      });
    box
      .querySelector<HTMLSelectElement>('[data-test="quality-cells"]')
      ?.addEventListener("change", (e) => {
        qualityCells = (e.target as HTMLSelectElement).value as Cells;
        // A bar of one kind's histogram is not a bar of the other's.
        if (typeof qualityShown === "number") qualityShown = null;
        refreshQuality();
      });
    box.querySelectorAll<HTMLButtonElement>(".histogram .bar").forEach((bar) =>
      bar.addEventListener("click", () => {
        const i = Number(bar.dataset.bin);
        qualityShown = qualityShown === i ? null : i;
        refreshQuality();
      }),
    );
    find("quality-show").addEventListener("change", (e) => {
      qualityShown = (e.target as HTMLInputElement).checked
        ? "threshold"
        : null;
      refreshQuality();
    });
    find("quality-below").addEventListener("change", (e) => {
      qualityLimit[qualityMetric] = Number(
        (e.target as HTMLInputElement).value,
      );
      refreshQuality();
    });
    find("quality-below").addEventListener("input", (e) => {
      box.querySelector('[data-test="quality-threshold"]')!.textContent =
        Number((e.target as HTMLInputElement).value).toFixed(2);
    });
    wireFidelity(box);
    find("quality-worst").addEventListener("click", () => {
      if (!q.worst) return;
      viewer.frameOn(q.worst.center, q.worst.size);
      say(
        `worst ${q.label} ${figure(q.worst.value)}, ` +
          (q.worst.face !== undefined
            ? `a quadrangle of face ${q.worst.face}`
            : `in block ${q.worst.block}`),
      );
    });
    box
      .querySelector('[data-test="curved-check"]')
      ?.addEventListener("click", () => {
        const answer = JSON.parse(kernel.direct.query("curved_quality", ""));
        curved = answer ? { revision, ...answer } : null;
        refreshQuality(false);
        if (!curved) return;
        say(
          curved.inverted
            ? `${curved.inverted} curved block${curved.inverted === 1 ? "" : "s"} inverted`
            : `every curved block is sound — worst scaled Jacobian ${figure(curved.min_scaled)}`,
        );
      });
  }

  /** The panel is generated from the theme's own keys, so a color added later
   *  needs no new markup. */
  function drawSwatches() {
    $("swatches").innerHTML = SWATCHES.map(
      ({ key, label }) =>
        `<label class="swatch">${label}` +
        `<input type="color" data-key="${key}" data-test="color-${key}"` +
        ` value="${prefs.theme[key]}" /></label>`,
    ).join("");
    for (const input of $("swatches").querySelectorAll("input")) {
      input.addEventListener("input", (e) => {
        const target = e.target as HTMLInputElement;
        setTheme({
          ...prefs.theme,
          [target.dataset.key as keyof Theme]: target.value,
        });
      });
    }
  }
  drawSwatches();

  $<HTMLInputElement>("show-ao").checked = prefs.ao;
  $("show-ao").addEventListener("change", (e) => {
    setOcclusion((e.target as HTMLInputElement).checked);
  });
  $<HTMLInputElement>("show-halo").checked = prefs.halo.visible;
  $("show-halo").addEventListener("change", (e) => {
    prefs.halo.visible = (e.target as HTMLInputElement).checked;
    savePrefs(prefs);
    // Straight away rather than at the next pointer movement: a box you
    // have just unticked while a halo is on screen is a box that did
    // nothing.
    if (!prefs.halo.visible) clearHover();
  });
  $<HTMLInputElement>("show-axes").checked = prefs.axes;
  $("show-axes").addEventListener("change", (e) => {
    prefs.axes = (e.target as HTMLInputElement).checked;
    viewer.axes.setVisible(prefs.axes);
    savePrefs(prefs);
  });
  $("preset-dark").addEventListener("click", () => setTheme(PRESETS.dark));
  $("preset-light").addEventListener("click", () => setTheme(PRESETS.light));

  // --- the folds ----------------------------------------------------------
  for (const section of $("drawer").querySelectorAll<HTMLDetailsElement>(
    ".section",
  )) {
    section.open = prefs.panels.includes(section.id);
  }
  // `toggle` does not bubble, so it is caught on the way down. Read off the
  // DOM rather than tracked: opening one group of a band closes the last,
  // and asking what is open afterwards cannot get that wrong.
  $("drawer").addEventListener(
    "toggle",
    () => {
      prefs.panels = [...$("drawer").querySelectorAll("details[open]")].map(
        (d) => d.id,
      );
      savePrefs(prefs);
    },
    true,
  );

  // --- planes of symmetry ---------------------------------------------------
  /** The colors the kernel draws the planes shown in, in turn: see
   *  `crates/gecko-cmd/src/mirrored.rs`. */
  const PLANE_COLORS = [
    "#eb8228",
    "#3c8ce1",
    "#50b45f",
    "#cd55aa",
    "#d2b92d",
    "#8269e1",
  ];
  /** The geometry the list was found for, and the list. Found only while
   *  the fold is open: finding them reads every node of the model. */
  let planesFor = -1;
  let planeList: SymmetryPlane[] = [];
  /** The planes shown, by number. */
  const planesShown = new Set<number>();

  function planeOf(p: SymmetryPlane) {
    return { point: p.point, normal: p.normal };
  }

  /** A percentage from one of the fold's fields as a share of the model's
   *  size, or nothing when it is empty or not a number: the kernel's own
   *  default then. */
  function percent(id: string): number | undefined {
    const v = Number($<HTMLInputElement>(id).value);
    return $<HTMLInputElement>(id).value.trim() !== "" &&
      Number.isFinite(v) &&
      v >= 0
      ? v / 100
      : undefined;
  }

  /** The plane typed in: a point and a normal. */
  function givenPlane() {
    const read = (ids: [string, string, string]) =>
      ids.map((id) => Number($<HTMLInputElement>(id).value) || 0) as [
        number,
        number,
        number,
      ];
    return {
      point: read(["given-px", "given-py", "given-pz"]),
      normal: read(["given-nx", "given-ny", "given-nz"]),
    };
  }

  /** Which way a plane faces, in a word when it is an axis's. */
  function facing(n: number[]): string {
    for (const [k, axis] of ["x", "y", "z"].entries()) {
      if (Math.abs(Math.abs(n[k]) - 1) < 1e-9) return `⟂ ${axis}`;
    }
    return `⟂ (${n.map((x) => x.toFixed(3)).join(", ")})`;
  }

  /** The planes ticked, found ones first and the typed one last: the order
   *  the kernel colors them in. */
  function planesWanted() {
    const wanted = planeList
      .filter((p) => planesShown.has(p.number))
      .map(planeOf);
    if ($<HTMLInputElement>("given-shown").checked) wanted.push(givenPlane());
    return wanted;
  }

  async function showPlanes() {
    // The names the view hangs on them, in the order they are sent.
    viewer.planeNames = [
      ...planeList
        .filter((p) => planesShown.has(p.number))
        .map((p) => `${p.number} · ${p.kind} ${facing(p.normal)}`),
      "another plane",
    ];
    const reply = await send({ op: "show_planes", planes: planesWanted() });
    after(reply);
  }

  /** Mirror the blocks across a plane, or make them symmetric about it —
   *  and the mesh exactly symmetric after, if asked. */
  async function bySymmetry(
    op: "mirror" | "symmetrize",
    plane: ReturnType<typeof givenPlane>,
  ) {
    const within = percent("planes-within");
    let reply = await send(
      op === "mirror" && within !== undefined
        ? { op, plane, tolerance: within }
        : { op, plane },
    );
    if (reply.ok && $<HTMLInputElement>("planes-mesh").checked) {
      const meshed = await send({ op: "mesh", segments: prefs.segments });
      if (meshed.ok) {
        const exact = await send({ op: "symmetrize_mesh", plane });
        reply = { ...exact, message: `${reply.message}; ${exact.message}` };
      } else {
        reply = meshed;
      }
    }
    after(reply);
  }

  function drawPlanes(generation: number) {
    const section = $<HTMLDetailsElement>("sec-planes");
    if (!section.open) return;
    if (generation !== planesFor) {
      planesFor = generation;
      planeList = kernel.planes(percent("planes-found"));
      if (planesShown.size) {
        planesShown.clear();
        void showPlanes();
      }
    }
    const shown = planeList.filter((p) => planesShown.has(p.number));
    // The typed plane, when shown, is drawn after the found ones.
    $("given-swatch").style.background = $<HTMLInputElement>("given-shown")
      .checked
      ? PLANE_COLORS[shown.length % PLANE_COLORS.length]
      : "transparent";
    $("planes").innerHTML =
      planeList.length === 0
        ? `<p class="aside">${
            generation < 0 || !kernel.stats().geometry.surfaces
              ? "No geometry: open one to find its planes."
              : "No plane of symmetry found on this model."
          }</p>`
        : planeList
            .map((p) => {
              const on = planesShown.has(p.number);
              const color = on
                ? PLANE_COLORS[shown.indexOf(p) % PLANE_COLORS.length]
                : "transparent";
              // How far off the model its mirror image is, when it is a
              // mirror: a hundredth of a percent is the facets' rounding.
              const what =
                p.kind === "cut"
                  ? `the model cut along surface${p.surfaces.length === 1 ? "" : "s"} ${p.surfaces.join(", ")}`
                  : p.off < 1e-4
                    ? "the model its own mirror image"
                    : `the model its own mirror image, to ${(100 * p.off).toPrecision(2)}% of its size`;
              return (
                `<div class="group plane" data-plane="${p.number}" data-test="plane">` +
                `<div class="top">` +
                `<label class="check"><input type="checkbox" data-test="plane-shown"` +
                `${on ? " checked" : ""} title="draw this plane" /></label>` +
                `<i class="swatch" style="background:${color}"></i>` +
                `<span class="plane-name">${p.number} · ${p.kind} ${facing(p.normal)}</span>` +
                `</div>` +
                `<div class="note">${what}</div>` +
                `<div class="actions">` +
                `<button data-test="plane-mirror" title="put the image of every block across this plane">mirror the blocks</button>` +
                `<button data-test="plane-symmetrize" title="move the nodes so that the blocks are symmetric about this plane">make symmetric</button>` +
                `</div>` +
                `</div>`
              );
            })
            .join("");
    for (const row of $("planes").querySelectorAll<HTMLElement>(".plane")) {
      const p = planeList.find((q) => q.number === Number(row.dataset.plane));
      if (!p) continue;
      const find = (test: string) =>
        row.querySelector<HTMLInputElement>(`[data-test="${test}"]`)!;
      find("plane-shown").addEventListener("change", (e) => {
        if ((e.target as HTMLInputElement).checked) planesShown.add(p.number);
        else planesShown.delete(p.number);
        void showPlanes();
      });
      find("plane-mirror").addEventListener(
        "click",
        () => void bySymmetry("mirror", planeOf(p)),
      );
      find("plane-symmetrize").addEventListener(
        "click",
        () => void bySymmetry("symmetrize", planeOf(p)),
      );
    }
  }
  $("sec-planes").addEventListener("toggle", () =>
    drawPlanes(kernel.stats().geometry.generation),
  );
  // The typed plane: drawn again as it is typed, when it is shown.
  $("given-shown").addEventListener("change", () => {
    drawPlanes(kernel.stats().geometry.generation);
    void showPlanes();
  });
  for (const id of ["px", "py", "pz", "nx", "ny", "nz"]) {
    $(`given-${id}`).addEventListener("change", () => {
      if ($<HTMLInputElement>("given-shown").checked) void showPlanes();
    });
  }
  $("given-mirror").addEventListener(
    "click",
    () => void bySymmetry("mirror", givenPlane()),
  );
  $("given-symmetrize").addEventListener(
    "click",
    () => void bySymmetry("symmetrize", givenPlane()),
  );
  // Another tolerance, another list.
  $("planes-found").addEventListener("change", () => {
    planesFor = -2;
    drawPlanes(kernel.stats().geometry.generation);
  });

  // --- the section -----------------------------------------------------------
  //
  // A way of looking, like the planes shown: not a step of undo, not in the
  // script. The plane is a point on it and its normal, as in ParaView: typed
  // in the fold, or dragged in the view — the ball moves the point, the
  // arrow's head turns the normal, the sheet slides along the normal. What
  // the normal points to is left out.
  type Vec = [number, number, number];
  const section: { origin: Vec | null; normal: Vec } = {
    origin: null,
    normal: [1, 0, 0],
  };
  const P = ["cut-px", "cut-py", "cut-pz"];
  const N = ["cut-nx", "cut-ny", "cut-nz"];
  /** The middle of the model and its half-diagonal, or null with nothing
   *  to cut. */
  function modelBox(): { middle: Vec; size: number } | null {
    const r = ([0, 1, 2] as const).map((k) => viewer.modelRange(k));
    if (r.some((x) => !x)) return null;
    const ranges = r as [number, number][];
    const middle = ranges.map(([lo, hi]) => (lo + hi) / 2) as Vec;
    const size = Math.hypot(...ranges.map(([lo, hi]) => hi - lo)) / 2 || 1;
    return { middle, size };
  }
  /** Six digits for a point, four for a normal: a box is narrow, and a
   *  direction to a ten-thousandth is as good as one to a millionth. */
  const round = (x: number, digits = 6) =>
    String(Number(x.toPrecision(digits)));
  /** Put the plane into the fields. */
  function showCut() {
    if (section.origin) {
      P.forEach(
        (id, k) => ($<HTMLInputElement>(id).value = round(section.origin![k])),
      );
    }
    N.forEach(
      (id, k) => ($<HTMLInputElement>(id).value = round(section.normal[k], 4)),
    );
  }
  /** Read the plane from the fields; a normal of nothing is not taken. */
  function readCut() {
    const o = P.map((id) => Number($<HTMLInputElement>(id).value));
    if (o.every(Number.isFinite)) section.origin = o as Vec;
    const n = N.map((id) => Number($<HTMLInputElement>(id).value));
    const length = Math.hypot(...n);
    if (n.every(Number.isFinite) && length > 0) {
      section.normal = n.map((x) => x / length) as Vec;
    }
  }
  /** Point the plane at the middle of the model, the first time there is
   *  a model to point it at. */
  function placeCut() {
    if (section.origin) return;
    const box = modelBox();
    if (!box) return;
    section.origin = box.middle;
    showCut();
  }
  /** The plane to the viewer, the kernel and the widget. */
  function applyCut(withWidget = true) {
    placeCut();
    const on = $<HTMLInputElement>("cut-on").checked;
    const o = section.origin;
    const n = section.normal;
    const plane =
      on && o
        ? { normal: [...n] as Vec, d: n[0] * o[0] + n[1] * o[1] + n[2] * o[2] }
        : null;
    viewer.setSection(plane);
    kernel.setSection(plane && [...plane.normal, plane.d]);
    if (kernel.stats().mesh.nodes !== undefined) viewer.setMesh(meshView());
    if (withWidget) placeWidget();
  }
  function placeWidget() {
    const box = modelBox();
    const shown =
      $<HTMLInputElement>("cut-on").checked &&
      $<HTMLInputElement>("cut-widget").checked &&
      $<HTMLDetailsElement>("sec-section").open &&
      section.origin !== null &&
      box !== null;
    viewer.setSectionWidget(
      shown
        ? { origin: section.origin!, normal: section.normal, size: box!.size }
        : null,
    );
  }
  let cutQueued = false;
  /** Once a frame at most, as the widget is dragged. */
  function queueCut() {
    if (cutQueued) return;
    cutQueued = true;
    requestAnimationFrame(() => {
      cutQueued = false;
      applyCut(false);
    });
  }
  /** Any setting of the plane turns the cut on: that is what it is for. */
  function cutOn() {
    $<HTMLInputElement>("cut-on").checked = true;
  }
  $("cut-on").addEventListener("change", () => applyCut());
  $("cut-widget").addEventListener("change", placeWidget);
  for (const id of [...P, ...N]) {
    $(id).addEventListener("change", () => {
      readCut();
      showCut();
      cutOn();
      applyCut();
    });
  }
  for (const k of [0, 1, 2] as const) {
    $(`cut-${"xyz"[k]}`).addEventListener("click", () => {
      const n: Vec = [0, 0, 0];
      n[k] = 1;
      section.normal = n;
      showCut();
      cutOn();
      applyCut();
    });
  }
  $("cut-camera").addEventListener("click", () => {
    section.normal = viewer.lineOfSight();
    showCut();
    cutOn();
    applyCut();
  });
  $("cut-center").addEventListener("click", () => {
    section.origin = null;
    placeCut();
    cutOn();
    applyCut();
  });
  $("cut-flip").addEventListener("click", () => {
    section.normal = section.normal.map((x) => (x === 0 ? 0 : -x)) as Vec;
    showCut();
    cutOn();
    applyCut();
  });
  $("sec-section").addEventListener("toggle", () => applyCut());

  // The widget is taken by hand ahead of every other press, as a control
  // point is: nothing else gets the gesture, and the camera stands aside.
  let widgetDrag = false;
  canvas.addEventListener(
    "pointerdown",
    (e) => {
      if (e.button !== 0 || e.shiftKey) return;
      const part = viewer.sectionWidgetAt(e.offsetX, e.offsetY);
      if (part === null) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      widgetDrag = true;
      canvas.setPointerCapture(e.pointerId);
      viewer.suspendCamera();
      viewer.beginSectionDrag(part, e.offsetX, e.offsetY);
    },
    { capture: true },
  );
  canvas.addEventListener(
    "pointermove",
    (e) => {
      if (!widgetDrag) {
        // Say what is under the pointer by the cursor: something to take.
        const over = viewer.sectionWidgetAt(e.offsetX, e.offsetY) !== null;
        if (over) canvas.style.cursor = "grab";
        else if (canvas.style.cursor === "grab") canvas.style.cursor = "";
        return;
      }
      e.stopImmediatePropagation();
      const to = viewer.dragSectionTo(e.offsetX, e.offsetY);
      if (!to) return;
      section.origin = to.origin;
      section.normal = to.normal;
      showCut();
      queueCut();
    },
    { capture: true },
  );
  canvas.addEventListener(
    "pointerup",
    (e) => {
      if (!widgetDrag) return;
      e.stopImmediatePropagation();
      widgetDrag = false;
      canvas.releasePointerCapture(e.pointerId);
      viewer.endSectionDrag();
      viewer.resumeCamera();
      canvas.style.cursor = "";
      applyCut();
    },
    { capture: true },
  );

  /** A box in a fold's own line toggles the group, never the fold. */
  function keepFolds(where: string) {
    for (const input of $(where).querySelectorAll("summary input")) {
      input.addEventListener("click", (e) => e.stopPropagation());
    }
  }

  // --- what the operations do ---------------------------------------------
  //
  // Not state in the kernel: each of these is an argument to the command it
  // belongs to, sent when that command is sent. The kernel's own constants
  // stay the default for anyone who sends none — a script, or this page
  // before anybody touched the slider.
  const share = (id: string, key: "margin" | "snap", most: number) => {
    const input = $<HTMLInputElement>(id);
    input.max = String(most);
    input.value = String(prefs.box[key]);
    const show = () => {
      $(`${id}-n`).textContent = `${+(prefs.box[key] * 100).toFixed(1)}%`;
    };
    show();
    input.addEventListener("input", () => {
      prefs.box[key] = Number(input.value);
      show();
      savePrefs(prefs);
    });
  };
  share("box-margin", "margin", MAX_BOX_MARGIN);
  share("snap", "snap", MAX_SNAP);

  // In degrees, as a crease is said: a share of nothing in particular.
  const mergeAngle = $<HTMLInputElement>("merge-angle");
  mergeAngle.max = String(MAX_MERGE_ANGLE);
  mergeAngle.value = String(prefs.merge.angle);
  $("merge-angle-n").textContent = `${prefs.merge.angle}°`;
  mergeAngle.addEventListener("input", () => {
    prefs.merge.angle = Number(mergeAngle.value);
    $("merge-angle-n").textContent = `${prefs.merge.angle}°`;
    savePrefs(prefs);
  });

  // Two of them, because smoothing is "how many times" and "how far each
  // time" and neither alone says anything useful.
  const rounds = $<HTMLInputElement>("smooth-rounds");
  rounds.max = String(MAX_SMOOTH_ROUNDS);
  rounds.value = String(prefs.smooth.rounds);
  $("smooth-rounds-n").textContent = String(prefs.smooth.rounds);
  rounds.addEventListener("input", () => {
    prefs.smooth.rounds = Number(rounds.value);
    $("smooth-rounds-n").textContent = String(prefs.smooth.rounds);
    savePrefs(prefs);
  });

  // Which smoothing R runs. Kept with the other two, and sent with them.
  const method = $<HTMLSelectElement>("smooth-method");
  method.value = prefs.smooth.method;
  method.addEventListener("change", () => {
    prefs.smooth.method = method.value as typeof prefs.smooth.method;
    savePrefs(prefs);
  });

  const outer = $<HTMLInputElement>("pillow-outer");
  outer.checked = prefs.pillow.outer;
  outer.addEventListener("change", () => {
    prefs.pillow.outer = outer.checked;
    savePrefs(prefs);
  });

  const howFar = $<HTMLInputElement>("smooth-share");
  howFar.value = String(prefs.smooth.share);
  const showShare = () => {
    $("smooth-share-n").textContent =
      `${Math.round(prefs.smooth.share * 100)}%`;
  };
  showShare();
  howFar.addEventListener("input", () => {
    prefs.smooth.share = Number(howFar.value);
    showShare();
    savePrefs(prefs);
  });

  const segments = $<HTMLInputElement>("segments");
  segments.max = String(MAX_SEGMENTS);
  segments.value = String(prefs.segments);
  $("segments-n").textContent = String(prefs.segments);
  segments.addEventListener("input", () => {
    prefs.segments = Number(segments.value);
    $("segments-n").textContent = String(prefs.segments);
    savePrefs(prefs);
  });

  // The blocks' degree is the kernel's, not a preference: a command, sent
  // once the slider is let go of rather than at every step on the way, and
  // shown from the stats, so that an undo or a script moves it too.
  const degree = $<HTMLInputElement>("degree");
  degree.addEventListener("input", () => {
    $("degree-n").textContent = degree.value;
  });
  degree.addEventListener("change", async () => {
    const reply = await send({
      op: "set_degree",
      degree: Number(degree.value),
    });
    message = reply.message;
    await refresh();
  });

  // --- how big the blocking is drawn --------------------------------------
  //
  // Pixels, not model units: both of these are about how easy a thing is to
  // see and to hit with a pointer, and that is a question about the screen.
  // Neither goes anywhere near the kernel.
  const drawnIn = (
    id: string,
    set: (px: number) => void,
    now: () => number,
    most: number,
  ) => {
    const input = $<HTMLInputElement>(id);
    input.max = String(most);
    input.value = String(now());
    const show = () => {
      $(`${id}-n`).textContent = `${now()}px`;
    };
    show();
    input.addEventListener("input", () => {
      set(Number(input.value));
      show();
      redraw();
    });
  };
  drawnIn(
    "node-size",
    (px) => (prefs.nodes.size = px),
    () => prefs.nodes.size,
    MAX_NODE_SIZE,
  );
  drawnIn(
    "edge-width",
    (px) => (prefs.edges.width = px),
    () => prefs.edges.width,
    MAX_EDGE_WIDTH,
  );
  drawnIn(
    "halo-size",
    (px) => (prefs.halo.size = px),
    () => prefs.halo.size,
    MAX_HALO_SIZE,
  );

  // --- how far back it can go ---------------------------------------------
  const history = $<HTMLInputElement>("history");
  history.max = String(MAX_HISTORY);
  history.value = String(prefs.history);
  $("history-n").textContent = String(prefs.history);
  history.addEventListener("input", () => {
    prefs.history = Number(history.value);
    $("history-n").textContent = String(prefs.history);
    savePrefs(prefs);
    void setHistory();
  });

  // --- how a saved picture comes out --------------------------------------
  const scale = $<HTMLSelectElement>("shot-scale");
  scale.value = String(
    SHOT_SCALES.includes(prefs.shot.scale) ? prefs.shot.scale : SHOT_SCALES[1],
  );
  scale.addEventListener("change", () => {
    prefs.shot.scale = Number(scale.value);
    savePrefs(prefs);
  });
  const transparent = $<HTMLInputElement>("shot-transparent");
  transparent.checked = prefs.shot.transparent;
  transparent.addEventListener("change", () => {
    prefs.shot.transparent = transparent.checked;
    savePrefs(prefs);
  });

  /**
   * Hold `W` — or shift — and drag: a rubber band over the handles.
   *
   * Registered before everything else that takes a press, and the others
   * stand aside while it is running — a shift-drag is a selection and
   * nothing else. The camera is suspended for the same reason it is during
   * a cut: Babylon would otherwise orbit underneath.
   *
   * It **adds** to what is already picked, so a model you cannot catch in
   * one rectangle can be caught in two.
   */
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || !(banding || e.shiftKey) || viewer.aimedAtGeometry)
      return;
    if (aiming !== null || growing) return;
    lasso = [e.offsetX, e.offsetY];
    canvas.setPointerCapture(e.pointerId);
    viewer.suspendCamera();
    drawLasso(lasso, lasso);
  });

  canvas.addEventListener("pointerup", (e) => {
    if (!lasso) return;
    const from = lasso;
    lasso = undefined;
    canvas.releasePointerCapture(e.pointerId);
    viewer.resumeCamera();
    $("lasso").hidden = true;
    const caught = viewer.nodesInRect(from[0], from[1], e.offsetX, e.offsetY);
    const now = [...new Set([...viewer.selectedNodes, ...caught])];
    viewer.selectNodes(now);
    sayNodes(now);
  });

  /** Where the band is, in the CSS pixels the canvas is laid out in. */
  function drawLasso(from: [number, number], to: [number, number]) {
    const box = $("lasso");
    const rect = canvas.getBoundingClientRect();
    box.hidden = false;
    box.style.left = `${rect.left + Math.min(from[0], to[0])}px`;
    box.style.top = `${rect.top + Math.min(from[1], to[1])}px`;
    box.style.width = `${Math.abs(to[0] - from[0])}px`;
    box.style.height = `${Math.abs(to[1] - from[1])}px`;
  }

  // Clicking the triad swings the view onto that axis. Checked before
  // anything else: it is an overlay, so it is in front.
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || lasso) return;
    pressedAt = [e.offsetX, e.offsetY];
    const axis = viewer.axes.pick(e.offsetX, e.offsetY);
    if (!axis) return;
    pressedAt = undefined;
    viewer.axes.lookDown(axis);
    say(`looking down ${axis}`);
  });

  // Pressing an edge begins a cut: the sheet lights up, and the pointer is
  // taken off the camera so that dragging sets the parameter rather than
  // turning the view.
  canvas.addEventListener("pointerdown", (e) => {
    if (
      e.button !== 0 ||
      aiming !== null ||
      viewer.aimedAtGeometry ||
      lasso ||
      ribbon
    )
      return;
    if (viewer.axes.pick(e.offsetX, e.offsetY)) return;
    // The one resolution order, asked once. A handle in front of the edge
    // still stands the cut aside — it just no longer does so by re-asking a
    // question `targetAt` has already answered.
    const target = viewer.targetAt(e.offsetX, e.offsetY);
    if (target?.kind !== "edge") return;
    const edge = target.name;

    aiming = edge;
    aimingWasSelected = viewer.selectedEdge === edge;
    canvas.setPointerCapture(e.pointerId);
    viewer.suspendCamera();
    // Lit, but not yet aimed: the parameter appears on the first movement.
    // Aiming on the press would leave a click telling you to let go of a
    // button you have already let go of.
    void selectEdge(edge);
  });

  // Pressing a face that is **already selected** grows a block out of it.
  // Any other face is how you turn the view, which is why this asks for a
  // selection first: a face fills the screen, and a drag from one cannot be
  // both an orbit and an extrusion.
  canvas.addEventListener("pointerdown", (e) => {
    if (
      e.button !== 0 ||
      aiming !== null ||
      growing ||
      sliding ||
      viewer.aimedAtGeometry ||
      lasso
    )
      return;
    if (viewer.axes.pick(e.offsetX, e.offsetY)) return;
    const target = viewer.targetAt(e.offsetX, e.offsetY);
    if (target?.kind !== "face") return;
    const surface: Pick = { face: target.face, block: target.block };
    const picked = viewer.selection;
    // Any of the selected faces, not only the first: several are selected
    // precisely so that one gesture can act on all of them, and which one
    // the pointer happens to be over is not a choice anybody made.
    const on = picked.find(
      (p) => p.face === surface.face && p.block === surface.block,
    );
    if (!on) return;

    // ⌥ slides the faces instead of growing from them. The modifier is free
    // by construction — the shortcut table refuses every press that has it —
    // where ⇧ is not: ⇧ bands, and ⇧ over a face lights its chord.
    if (e.altKey) {
      if (!viewer.beginSlide(on, picked)) return;
      sliding = true;
      canvas.setPointerCapture(e.pointerId);
      viewer.suspendCamera();
      return;
    }

    // A face of an open sheet may be dragged either way: it has no
    // inside, and which way it is wound is not something the screen says.
    if (!viewer.beginExtrusion(surface, isPatch(surface))) return;
    growing = true;
    canvas.setPointerCapture(e.pointerId);
    viewer.suspendCamera();
  });

  // --- picking faces, and aiming a cut ------------------------------------
  /** How far the pointer may travel and still count as a click. Dragging from
   *  a face is how you orbit the view, and it must not also select it. */
  const CLICK_SLOP = 4;
  /** The key held to draw a band round handles, matched by its character
   *  so it is the key printed `W` whatever the layout. */
  const LASSO_KEY = "w";
  /** How close to an end a cut may be aimed. The kernel refuses 0 and 1 —
   *  a cut there is not a cut — so the pointer never asks for them. */
  const CUT_MARGIN = 0.02;
  let pressedAt: [number, number] | undefined;
  /** The edge a cut is being aimed along, while the pointer is down on it. */
  let aiming: number | null = null;
  let aimingWasSelected = false;
  /** Whether a face is being pulled out into a block. */
  let growing = false;
  /** Where a rubber band was begun, while the pointer is down on one. */
  let lasso: [number, number] | undefined;
  /**
   * Whether the key that opens a band is held.
   *
   * `W` or shift. A letter rather than a modifier alone because that is
   * the one your left hand is already on, and because it is tracked here
   * rather than read off the event: a window that loses focus mid-gesture
   * would otherwise leave it held for ever.
   */
  let banding = false;
  /** Whether a drag is sliding faces rather than growing a block from one. */
  let sliding = false;
  window.addEventListener("keydown", (e) => {
    if (e.key.toLowerCase() === LASSO_KEY) banding = true;
    if (e.key === "Shift") showChord(true);
  });
  window.addEventListener("keyup", (e) => {
    if (e.key.toLowerCase() === LASSO_KEY) banding = false;
    if (e.key === "Shift") showChord(false);
  });
  // A window that loses focus with a key held never sees the key go up, and
  // a chord still lit over a model nobody is looking at is a lie.
  window.addEventListener("blur", () => {
    banding = false;
    // A gesture whose pointer events will never arrive is a model left
    // where the last frame put it, with nothing on its way to settle it.
    if (sliding) {
      sliding = false;
      viewer.cancelSlide();
      viewer.resumeCamera();
    }
    showChord(false);
  });

  canvas.addEventListener("pointermove", (e) => {
    if (lasso) drawLasso(lasso, [e.offsetX, e.offsetY]);
    if (laying) {
      viewer.aimLaying(
        laying.corners.map((c) => c.at),
        cornerUnder(e.offsetX, e.offsetY)?.at ?? null,
      );
    }
    if (aiming !== null) aimAt(e.offsetX, e.offsetY);
    if (growing) {
      const height = viewer.aimExtrusion(e.offsetX, e.offsetY);
      if (height !== null)
        say(`extruding ${height.toFixed(2)} — let go to build`);
    }
    if (sliding) {
      const by = viewer.aimSlide(e.offsetX, e.offsetY);
      if (by !== null) say(`sliding ${by.toFixed(2)} — let go to move`);
    }
    // A halo while something is being dragged is noise: what a click would
    // take is not the question any more — the pointer is already answering
    // another one.
    if (aiming === null && !growing && !sliding && !lasso) {
      hover(e.offsetX, e.offsetY);
    } else {
      clearHover();
    }
  });

  // A ring left behind by a pointer that has gone is a ring around nothing
  // in particular.
  canvas.addEventListener("pointerleave", () => clearHover());

  canvas.addEventListener("pointerup", (e) => {
    if (e.button !== 0 || !pressedAt) return;
    const [x, y] = pressedAt;
    pressedAt = undefined;
    const moved = Math.hypot(e.offsetX - x, e.offsetY - y) > CLICK_SLOP;

    if (sliding) {
      canvas.releasePointerCapture(e.pointerId);
      viewer.resumeCamera();
      sliding = false;
      // Pressed and let go on the spot is a click, not a move — and a
      // click with ⌥ down is still a click.
      if (!moved) {
        viewer.cancelSlide();
        return;
      }
      const slide = viewer.endSlide();
      if (slide) void slideFaces(slide);
      return;
    }

    if (growing) {
      canvas.releasePointerCapture(e.pointerId);
      viewer.resumeCamera();
      growing = false;
      const from = viewer.growingFrom;
      const height = viewer.grownBy;
      viewer.endExtrusion();
      // Pressed and let go on the spot is a click, not an extrusion, and
      // falls through to the selection below — a selected face you click
      // again is a face you are letting go of.
      if (moved && from && height !== null) {
        void extrude(from, height);
        return;
      }
    }
    if (aiming !== null) {
      canvas.releasePointerCapture(e.pointerId);
      viewer.resumeCamera();
      const edge = aiming;
      aiming = null;
      // Moved along it: that was a cut being aimed. Pressed and released on
      // the spot: that was a click, and a click on the edge that was already
      // lit puts it out.
      if (moved) void cut(edge);
      else if (aimingWasSelected) clearSelection();
      else viewer.aimCut(null);
      return;
    }
    if (moved) return;
    // Laying a slab, a click is a corner and nothing else: the selection is
    // not what the gesture is about, and a click that also picked a face
    // would leave one behind every corner.
    if (ribbon) {
      void ribbonEdge(x, y);
      return;
    }
    if (laying) {
      void layCorner(x, y);
      return;
    }
    // One function for all of it. Aimed at the geometry it offers the
    // geometry and nothing of the block structure — which is the whole
    // reason for the mode: the two are at the same pixels, and whichever
    // answered first would hide the other. Aimed at the blocks it is the
    // smallest target first, a handle before a line before the surface
    // behind them, each being the thing you had to aim at to hit it.
    //
    // A press and release on a handle without moving is a click on that
    // node, which picks it — the drag behavior has already decided it was
    // not a drag.
    const target = viewer.targetAt(x, y);
    if (target?.kind === "spot") {
      toggleEntity(target.spot);
      return;
    }
    if (target?.kind === "node") {
      pickNode(target.name);
      return;
    }
    if (target?.kind === "block") {
      chooseBlock(target.block);
      return;
    }
    // An edge cannot be the answer here: pressing one sets `aiming`, and
    // this listener has already returned above while it is set. Asked
    // rather than assumed, so that if some gesture does reach this line
    // with an edge under the pointer, it still picks the face behind it as
    // it always did.
    const surface: Pick | null =
      target?.kind === "face"
        ? { face: target.face, block: target.block }
        : target?.kind === "edge"
          ? viewer.pickSurface(x, y)
          : null;
    // Nothing under the pointer at all: the background is how you let go of
    // everything, whichever kind of selection it was.
    if (surface === null) clearSelection();
    else choose(surface);
  });

  /** Turn a pointer position into a parameter along the edge being aimed. */
  function aimAt(x: number, y: number) {
    if (aiming === null) return;
    // Along the edge as it is drawn: its curve, when it is curved.
    const along = viewer.paramOnScreen(aiming, x, y);
    if (along === null) return;
    const t = Math.min(1 - CUT_MARGIN, Math.max(CUT_MARGIN, along));
    viewer.aimCut(t);
    say(`cut at ${t.toFixed(2)} — let go to cut`);
  }

  /**
   * Move the faces that were slid, as one command and one step of undo.
   *
   * A move and not a rebuild: `move_node` carries the rest by the offset
   * the first one asked for, which is exactly a translation — and each node
   * still does with it what its own classification allows, so a corner on a
   * curve slides along that curve and a frozen one stays.
   */
  async function slideFaces(slide: {
    node: number;
    to: [number, number, number];
    carrying: number[];
  }) {
    const reply = await send({
      op: "move_node",
      node: slide.node,
      to: slide.to,
      carrying: slide.carrying,
      snap: prefs.box.snap,
    });
    message = reply.message;
    // The faces are where they were put, so the selection still means
    // something: a slide can be followed by another.
    if (!(await refreshNodes())) await refresh();
  }

  async function extrude(from: Pick, height: number) {
    // A face of an open sheet raises the **whole** sheet: half a patch
    // cannot be raised, since a block welded to the other half is not
    // something the map can hold. Same gesture, and the kernel's own
    // answer about which face this is.
    //
    // A face of a block takes the whole selection with it, in one command:
    // two faces that meet have to go up together or the edge they share
    // goes up twice, and the blocks lean on each other instead of being
    // welded along the face it becomes.
    const picked = viewer.selection;
    const faces = picked.some(
      (p) => p.face === from.face && p.block === from.block,
    )
      ? picked
      : [from];
    const reply = await send(
      isPatch(from)
        ? { op: "extrude_patch", face: from.face, height }
        : {
            op: "extrude_face",
            faces: faces.map((p) => ({ face: p.face, block: p.block })),
            height,
          },
    );
    // That face has a block on each side now, so holding it selected would
    // leave the panel offering to grow from something that cannot be.
    clearSelection();
    message = reply.message;
    // Not framed: you are looking at the thing you just built.
    await refresh();
  }

  async function cut(edge: number) {
    const at = viewer.aimedAt;
    viewer.aimCut(null);
    if (at === null) return;
    const reply = await send({ op: "split_sheet", edge, at });
    // Every name on the sheet means something else now, this edge included.
    clearSelection();
    message = reply.message;
    await refresh();
  }

  /**
   * Light up the sheet of hexahedra through an edge.
   *
   * Nothing is cut yet: this is the sheet, shown, so that what a cut would
   * touch is visible before there is a cut. Clicking the same edge again
   * puts it out.
   */
  async function chooseEdge(edge: number) {
    if (viewer.selectedEdge === edge) {
      clearSelection();
      return;
    }
    await selectEdge(edge);
  }

  /** Light the sheet through an edge, whether or not it was already lit. */
  async function selectEdge(edge: number) {
    choose(null);
    const sheet = kernel.sheet(edge);
    if (!sheet.ok) {
      viewer.showSheet([]);
      viewer.selectedEdge = null;
      say(sheet.error);
      return;
    }
    viewer.selectedEdge = edge;
    order = order.filter((kind) => kind !== "edge");
    noted("edge", true);
    showVerbs();
    viewer.showSheet(sheet.edges);
    lit = sheet.segments;
    $<HTMLButtonElement>("remove").disabled = false;
    // The block count, not just the edges: it is what a removal would take
    // away, and taking out more than you meant to looks like a hole. And
    // how many segments it is in, because that is the number `-` and `=`
    // are about to change.
    say(
      `sheet through edge ${edge} — ${sheet.edges.length} edges` +
        ` across ${sheet.blocks} block${sheet.blocks === 1 ? "" : "s"},` +
        ` ${sheet.segments} segments, drag along it to cut`,
    );
  }

  /**
   * The layer of blocks the view has been narrowed to, while that is where
   * you are standing.
   *
   * `cameFrom` is the layer stepped from and `heading` which way that step
   * went. Together they are what makes an arrow keep going the same way: a
   * layer has two beside it and neither is "left", so the one to step to is
   * whichever is **not** where you came from, and the other arrow goes back
   * to it.
   */
  let layer: {
    sheet: number;
    beside: [number | null, number | null];
    cameFrom: number | null;
    heading: 1 | -1;
  } | null = null;

  /**
   * Look at the lit sheet's layer of blocks and nothing else.
   *
   * A place to stand rather than a mode to be in: picking, dragging and
   * every edit work in here exactly as they do outside, and what changes is
   * only what is on screen. Which is the point — a face in the middle of a
   * hundred blocks cannot be clicked on through the ninety-nine in front of
   * it, and taking them off the screen is the whole of the remedy.
   */
  function enterLayer() {
    if (layer) {
      leaveLayer();
      return;
    }
    const edge = viewer.selectedEdge;
    if (edge === null) {
      say("light a sheet first — click an edge");
      return;
    }
    standOn(edge, null, 1);
  }

  /** Narrow the view to the layer through this edge. */
  function standOn(
    edge: number,
    cameFrom: number | null,
    heading: 1 | -1,
  ): boolean {
    const cells = kernel.sheetCells(edge);
    if (!cells.ok) {
      say(cells.error);
      return false;
    }
    // By the name the kernel gives the layer rather than by the edge that
    // was clicked: a layer has as many names as it has edges, and stepping
    // compares the one beside you with the one you came from.
    layer = { sheet: cells.sheet, beside: cells.beside, cameFrom, heading };
    viewer.showOnly(cells);
    const ways = cells.beside.filter((b) => b !== null).length;
    say(
      `the layer through edge ${edge} — ${cells.blocks.length} block` +
        `${cells.blocks.length === 1 ? "" : "s"}, ` +
        (ways === 2
          ? "one each way"
          : ways === 1
            ? "one way on"
            : "nothing beside it") +
        ", ← → to step, Esc to come back out",
    );
    return true;
  }

  /** Back to the whole model. */
  function leaveLayer() {
    if (!layer) return;
    layer = null;
    viewer.showOnly(null);
    say("the whole model again");
  }

  /** Step to the layer next door, the way the arrow points. */
  async function stepLayer(heading: 1 | -1) {
    if (!layer) return;
    const [first, second] = layer.beside;
    // The one we did not arrive from, which is where carrying on leads.
    const onward = first === layer.cameFrom ? second : first;
    const target =
      heading === layer.heading
        ? onward
        : (layer.cameFrom ?? (onward === first ? second : first));
    if (target === null) {
      say("no layer that way");
      return;
    }
    const from = layer.sheet;
    // The sheet comes with you: what is lit is the layer you are in, so
    // `Del`, `N` and the segment keys go on meaning what is on screen.
    await selectEdge(target);
    standOn(target, from, heading);
  }

  /**
   * The layer you are standing in, re-read after a change.
   *
   * An edit can take its blocks away or give them other names, and a filter
   * made of names nothing answers to hides the model entirely. So it is
   * asked again every redraw, and a layer that has gone puts you back out
   * rather than leaving you looking at nothing.
   */
  function restandLayer() {
    if (!layer) return;
    const cells = kernel.sheetCells(layer.sheet);
    if (!cells.ok || cells.blocks.length === 0) {
      layer = null;
      viewer.showOnly(null);
      message = "the layer is gone — the whole model again";
      return;
    }
    layer.sheet = cells.sheet;
    layer.beside = cells.beside;
    viewer.showOnly(cells);
  }

  /** Nothing selected: no faces, no sheet. */
  /**
   * Which verbs the two selections make available.
   *
   * Attaching needs something to put — nodes, an edge or faces — and
   * entities of one dimension to put it on, and a button that tells you so
   * before you press it beats a message that tells you afterwards.
   */
  function showVerbs() {
    const entities = viewer.geomSelection;
    const something =
      viewer.selectedNodes.length > 0 ||
      viewer.selectedEdge !== null ||
      viewer.selection.length > 0;
    $<HTMLButtonElement>("attach").disabled =
      !something ||
      entities.length === 0 ||
      entities.some((s) => s.dim !== entities[0].dim);
    // P lays a fun sheet along picked surfaces, or a pair round picked
    // curves, as it pillows picked faces.
    $<HTMLButtonElement>("pillow").disabled =
      viewer.selection.length === 0 &&
      viewer.selectedBlocks.length === 0 &&
      pickedSurfaces().length === 0 &&
      pickedCurves().length === 0;
  }

  function clearSelection() {
    if (laying) {
      stopLaying("given up");
      return;
    }
    if (ribbon) {
      stopRibbon("ribbon done");
      return;
    }
    viewer.selectedEdge = null;
    viewer.showSheet([]);
    viewer.selectGeom([]);
    viewer.selectNodes([]);
    viewer.selectBlocks([]);
    order = [];
    showVerbs();
    choose(null);
  }

  /**
   * Which selection each click added to, oldest first.
   *
   * Every selection is already in the order it was clicked; what this adds
   * is **which** of them the last click went to, so that one wrong click
   * can be taken back rather than the whole selection. Without it, picking
   * three nodes, then a face, then another node leaves nothing that knows
   * what "the last one" was.
   */
  let order: Picked[] = [];

  /** The kinds of thing a click can add to a selection. */
  type Picked = "node" | "face" | "block" | "entity" | "edge";

  /** Note that a click added one, or took one back. */
  function noted(kind: Picked, added: boolean) {
    if (added) order.push(kind);
    // The last entry of that kind, not the last entry: unpicking the
    // middle node of three leaves two, and which two does not matter —
    // what matters is that the tally stays right.
    else {
      const at = order.lastIndexOf(kind);
      if (at >= 0) order.splice(at, 1);
    }
  }

  /**
   * Drop the last thing picked, and leave the rest alone.
   *
   * `Esc` lets go of everything, which is a lot to pay for one wrong
   * click in a selection it took a while to build. Each kind of selection
   * already has a toggle — clicking a thing twice puts it out — so this is
   * that toggle, aimed at whatever was picked last.
   */
  function unpick() {
    // From the top, past any kind whose selection has since been emptied
    // from elsewhere: a cut can consume a node, and the order is a record
    // of clicks rather than the selection itself.
    while (order.length) {
      const kind = order[order.length - 1];
      const nodes = viewer.selectedNodes;
      const faces = viewer.selection;
      const entities = viewer.geomSelection;
      if (kind === "node" && nodes.length) {
        pickNode(nodes[nodes.length - 1]);
        return;
      }
      if (kind === "face" && faces.length) {
        choose(faces[faces.length - 1]);
        return;
      }
      const blocks = viewer.selectedBlocks;
      if (kind === "block" && blocks.length) {
        chooseBlock(blocks[blocks.length - 1]);
        return;
      }
      if (kind === "entity" && entities.length) {
        toggleEntity(entities[entities.length - 1]);
        return;
      }
      if (kind === "edge" && viewer.selectedEdge !== null) {
        viewer.selectedEdge = null;
        viewer.showSheet([]);
        order.pop();
        showVerbs();
        say("the edge is let go");
        return;
      }
      order.pop();
    }
    say("nothing picked to let go of");
  }

  /**
   * Pick a node, or put it out again.
   *
   * There was no such thing until now: a node was something you dragged
   * and nothing else. Freezing and unclassifying are things you say about
   * one, so one has to be nameable without being moved.
   */
  function pickNode(name: number) {
    const picked = viewer.selectedNodes;
    const out = picked.includes(name);
    const now = out ? picked.filter((n) => n !== name) : [...picked, name];
    viewer.selectNodes(now);
    noted("node", !out);
    sayNodes(now);
  }

  /**
   * What the readout says about the nodes in hand.
   *
   * One of them is worth describing — what it is on, whether it moves —
   * because that is the question you clicked it to ask. Four of them are
   * worth counting, and how many are already on the geometry, because the
   * question then is whether the gesture you are about to make has
   * anything left to do.
   */
  function sayNodes(now: readonly number[]) {
    showVerbs();
    if (now.length === 0) {
      say("");
      return;
    }
    if (now.length === 1) {
      const state = viewer.nodeState(now[0]);
      const on = state?.on ? ` on ${spotName(state.on)}` : " on nothing";
      say(`node ${now[0]}${on}${state?.frozen ? ", frozen" : ""}`);
      return;
    }
    const pinned = now.filter((n) => viewer.nodeState(n)?.on).length;
    say(`${now.length} nodes — ${pinned} on the geometry`);
  }

  /**
   * Add a geometric entity to the selection, or take it out again.
   *
   * Its own list rather than the face selection's: a surface of the
   * geometry and a face of the blocking are different things, and the
   * verbs that act on them are different verbs.
   */
  function toggleEntity(spot: Spot) {
    const same = (a: Spot, b: Spot) => a.dim === b.dim && a.tag === b.tag;
    // A merge is drawn as one entity under its own tag, so a click on it
    // is a click on the merge: nothing to gather here.
    const picked = viewer.geomSelection;
    const out = picked.some((s) => same(s, spot));
    const now = out ? picked.filter((s) => !same(s, spot)) : [...picked, spot];
    viewer.selectGeom(now);
    noted("entity", !out);
    showVerbs();
    say(
      now.length === 0
        ? "nothing selected — a box would take the whole geometry"
        : now.length === 1
          ? `${spotName(now[0])} selected` +
            (now[0].dim === 2 && now[0].tag > 0
              ? " — Q lays a quadrangle on it, P a fun sheet along it"
              : now[0].dim === 1 && now[0].tag > 0
                ? " — P lays a pair of 3-fun sheets round it"
                : "")
          : mergeable(now)
            ? `${now.length} ${now[0].dim === 1 ? "curves" : "surfaces"} selected — K merges them into one`
            : `${now.length} entities selected`,
    );
  }

  /** Two curves or more, or two surfaces or more, and nothing else. */
  function mergeable(picked: readonly Spot[]): boolean {
    const dim = picked[0]?.dim;
    return (
      picked.length >= 2 &&
      (dim === 1 || dim === 2) &&
      picked.every((s) => s.dim === dim)
    );
  }

  /**
   * Merge the picked curves, or the picked surfaces, of the geometry into
   * one: said once of the model, so that `K` puts the blocking on the
   * merge rather than every cell having to be told.
   */
  async function mergePicked() {
    const picked = viewer.geomSelection;
    const dim = picked[0]?.dim;
    if (!mergeable(picked)) {
      say(
        "pick two curves or more, or two surfaces or more — press M, click them, then K",
      );
      return;
    }
    const reply = await send({
      op: "merge",
      dim,
      tags: picked.map((s) => s.tag),
    });
    if (reply.ok) viewer.selectGeom([]);
    message = reply.message;
    await refresh();
  }

  /** Merge whatever meets smoothly: what a CAD export cut a closed curve
   *  or surface into, put back together. */
  async function mergeSmooth() {
    const reply = await send({ op: "merge_smooth", angle: prefs.merge.angle });
    message = reply.message;
    await refresh();
  }

  /**
   * Whether the mouse is aimed at the geometry or at the blocks.
   *
   * Said in two places, because a mode you cannot see is a mode you click
   * twice to find out about: the button wears the icon of the mode it is
   * in, and the readout names it in the same blue the status line uses.
   * Not *also* announced in the status line — that line is for what just
   * happened, and a standing fact repeated there pushes out the message
   * about the thing you actually did.
   */
  function setPicking(at: "blocks" | "geometry") {
    viewer.setPicking(at);
    $("picking").setAttribute("aria-pressed", String(at === "geometry"));
    $("picking").title =
      at === "geometry" ? "Aim at the blocks — M" : "Aim at the geometry — M";
    sayAim();
    // Both selections stay. They used to be cleared on the way through,
    // on the grounds that a selection you cannot see is a mystery — but
    // the two are made to be held at once now: a handful of nodes and the
    // entity to put them on are picked in different modes and used
    // together. `Esc` is how you let go.
  }

  /**
   * The mode, and the cell the pointer is over.
   *
   * One line rather than two readouts: which of the two kinds of thing a
   * click would take and *which* of them it would take are the same
   * question asked at two depths, and they are most use read together. The
   * halo says where; this says what, which a halo cannot — classifying onto
   * a curve means knowing it is curve 7 and not curve 8.
   */
  function sayAim() {
    const mode = viewer.aimedAtGeometry ? "picking geometry" : "picking blocks";
    const target = viewer.targeted;
    $("aim").textContent =
      target === null ? mode : `${mode} — ${nameOf(target)}`;
  }

  /** How a target reads. A face carries both names because that is what it
   *  is: the quadrangles are listed per (face, block) pair, and which
   *  block's side you are on decides what gluing and removing do. */
  function nameOf(target: Target): string {
    switch (target.kind) {
      case "node":
        return `node ${target.name}`;
      case "edge":
        return `edge ${target.name}`;
      case "face":
        return `face ${target.face} of block ${target.block}`;
      case "block":
        return `block ${target.block}`;
      case "spot":
        return spotName(target.spot);
    }
  }

  /**
   * Ring what the pointer is over, at most once a frame.
   *
   * The resolution is up to three `scene.pick`s deep and each of them may
   * ask the shell where it is as well, while a mouse dragged across the
   * window delivers moves faster than frames are drawn. So the position is
   * remembered and the question asked once, in front of the frame that
   * would show the answer.
   */
  let hoverAt: [number, number] | null = null;
  let hoverQueued = false;

  function hover(x: number, y: number) {
    hoverAt = [x, y];
    if (hoverQueued) return;
    hoverQueued = true;
    requestAnimationFrame(() => {
      hoverQueued = false;
      if (!hoverAt) return;
      viewer.showHover(
        prefs.halo.visible ? targetUnder(hoverAt[0], hoverAt[1]) : null,
      );
      sayAim();
    });
  }

  /** No halo, and no name beside the mode. */
  function clearHover() {
    hoverAt = null;
    viewer.showHover(null);
    sayAim();
  }

  /**
   * The cell a click would take, whatever is going on.
   *
   * While a quadrangle is being laid that is `cornerUnder`'s answer and not
   * `targetAt`'s, because laying asks a different question: it prefers the
   * handle that is **on** the geometry to the one a fraction of a pixel in
   * front of it. A halo drawn from the other rule would ring the node the
   * click does not take, which is the one thing a halo must never do.
   */
  function targetUnder(x: number, y: number): Target | null {
    if (laying) return cornerUnder(x, y)?.target ?? null;
    if (ribbon) {
      const edge = viewer.pickEdge(x, y);
      return edge === null ? null : { kind: "edge", name: edge };
    }
    return viewer.targetAt(x, y);
  }

  /** How many segments the lit sheet is in, as the kernel last said. */
  let lit = 0;

  /**
   * Make the lit sheet finer or coarser.
   *
   * On the sheet, which is the only thing it can be on: every edge of one
   * has to carry the same number or the mesh has nothing to match along
   * the faces between them. The kernel does the spreading; this says by
   * how much.
   */
  async function resegment(by: number) {
    const edge = viewer.selectedEdge;
    if (edge === null) {
      say("light a sheet first — click an edge");
      return;
    }
    const segments = Math.max(1, lit + by);
    const reply = await send({ op: "set_segments", edge, segments });
    message = reply.message;
    if (reply.ok) lit = segments;
    say(message);
  }

  /**
   * `K`: put the whole blocking on the geometry — or, aiming at the
   * geometry with two pieces of it or more in hand, merge them.
   *
   * One key for both because they are the two halves of one job: say once
   * what the model's pieces are, then put the blocking on them. Which one
   * is meant is plain from the mode and the selection — a merge needs two
   * curves or two surfaces picked, and they are only picked while aiming
   * at the geometry. The toolbar's button classifies, whatever is picked.
   */
  async function classifyOrMerge() {
    if (viewer.aimedAtGeometry && viewer.geomSelection.length >= 2) {
      await mergePicked();
      return;
    }
    await classify();
  }

  /** Put the whole blocking on the geometry. */
  async function classify() {
    const reply = await send({ op: "classify", tolerance: prefs.box.snap });
    message = reply.message;
    await refresh();
  }

  /**
   * Put the selected nodes on the selected geometric entity, and move them
   * there.
   *
   * The fast way onto a model, and the only way onto an entity of your
   * choosing: `K` puts the whole blocking on whatever is nearest, which is
   * right until it is not — the four corners of a box round a cylinder are
   * nearer the tube than the circle they are meant to follow.
   *
   * One entity, several nodes: that is the shape of the act. Both
   * selections are let go afterwards, because the next four corners and
   * the next curve are the next gesture.
   */
  /**
   * Lay a quadrangle on the picked surface.
   *
   * The beginning of a surface blocking: the kernel chooses the four
   * corners of the surface the boundary turns a right angle at, and the
   * face comes back classified — corners on corners, sides on the curves
   * between them, face on the surface.
   */
  /**
   * The corners placed so far for a quadrangle being laid, or nothing when
   * none is being laid. Four of them close it.
   *
   * Each carries what it is lying on as well as where it is: the face
   * arrives already following the model, in one command, rather than being
   * classified afterwards in a second step somebody could forget. `surface`
   * is the one that was picked when the laying started, if one was — the
   * quadrangle itself goes on it.
   */
  let laying:
    | {
        surface: number | null;
        /** What the pointer was aimed at before the mode took it. */
        was: "blocks" | "geometry";
        corners: { at: [number, number, number]; on: Spot | null }[];
      }
    | undefined;

  /**
   * Start, or give up on, laying a quadrangle on four points.
   *
   * A face and not a thin block, and that is the lesson of trying it the
   * other way round: a block has an inside, so laying one by hand means
   * saying which side the material is on and how thick it is, and four
   * clicks say neither. A sheet has no inside. The height comes later, once,
   * for the whole strip, by dragging it — which is what `extrude_patch` is.
   */
  function layFace() {
    if (laying) {
      stopLaying("given up");
      return;
    }
    if (viewer.geomCount("surfaces") === 0) {
      say("load a geometry first — a quadrangle is laid on one");
      return;
    }
    // Said, not worked out: if a surface is picked, the quadrangle goes on
    // it. Otherwise only its corners are classified.
    const picked = viewer.geomSelection;
    const surface =
      picked.length === 1 && picked[0].dim === 2 ? picked[0].tag : null;
    // Aimed at the geometry for the duration, so that nothing of the block
    // structure answers the pointer: a corner goes on the model or on a
    // handle, and an edge of a block lighting up under the pointer is an
    // offer the mode cannot take. Handed back when the mode ends.
    const was = viewer.aimedAtGeometry ? "geometry" : "blocks";
    laying = { surface, was, corners: [] };
    setPicking("geometry");
    viewer.showLaying([]);
    say(
      surface === null
        ? "lay a quadrangle: click four corners on the geometry — Esc gives up"
        : `lay a quadrangle on surface ${surface}: click four corners — Esc gives up`,
    );
  }

  function stopLaying(why?: string) {
    const was = laying?.was;
    laying = undefined;
    viewer.showLaying([]);
    if (was) setPicking(was);
    if (why) say(why);
  }

  /**
   * The corner a click at these coordinates would place, and what it would
   * be lying on — or nothing, if there is neither a handle nor geometry
   * under the pointer.
   *
   * One function for the click and for the preview, so that what is drawn
   * before the click is what the click does. A handle first, and the one
   * **on the geometry**: a block resting on a surface has a node inside
   * the material a fraction of a pixel behind each of the ones on it, and
   * the hidden one is never the corner anybody means.
   */
  function cornerUnder(
    x: number,
    y: number,
  ): {
    at: [number, number, number];
    on: Spot | null;
    /** The cell the corner would be taken from, for the halo to ring. The
     *  same answer, so the ring and the click cannot part company. */
    target: Target;
  } | null {
    const node = viewer.pickHandle(x, y);
    const at = node === null ? null : viewer.nodePosition(node);
    if (node !== null && at) {
      return {
        at,
        on: viewer.nodeState(node)?.on ?? null,
        target: { kind: "node", name: node },
      };
    }
    const placed = viewer.pickOnGeometry(x, y);
    return placed === null
      ? null
      : {
          at: placed.at,
          on: placed.spot,
          target: { kind: "spot", spot: placed.spot },
        };
  }

  /**
   * One corner, where the pointer is.
   *
   * A click near a handle takes **that node's place** rather than making a
   * point of its own, which is how a quadrangle comes to be laid against
   * another and welded to it. Otherwise the geometry under the pointer
   * answers, corners before curves before surfaces — which is the
   * preference the tolerance is made of, a corner being a small ball and a
   * curve a thin ribbon.
   */
  async function layCorner(x: number, y: number) {
    if (!laying) return;
    const corner = cornerUnder(x, y);
    if (!corner) {
      say("nothing there to put a corner on — click the geometry or a handle");
      return;
    }
    laying.corners.push(corner);
    viewer.showLaying(laying.corners.map((c) => c.at));
    if (laying.corners.length < 4) {
      const left = 4 - laying.corners.length;
      say(
        `${laying.corners.length} of 4 — ${left} more corner${
          left === 1 ? "" : "s"
        }`,
      );
      return;
    }
    const corners = laying.corners.map((c) => c.at);
    const on = laying.corners.map((c) => c.on);
    const surface = laying.surface;
    stopLaying(undefined);
    const reply = await send(
      surface === null
        ? { op: "add_face", corners, on }
        : { op: "add_face", corners, on, surface },
    );
    message = reply.message;
    await refresh();
  }

  /** Take back the corner last placed. */
  function unlayCorner() {
    if (!laying?.corners.length) return;
    laying.corners.pop();
    viewer.showLaying(laying.corners.map((c) => c.at));
    say(`${laying.corners.length} of 4 — ⌫ again to take back another`);
  }

  /**
   * Laying a ribbon of faces between edges: the surface the faces go on,
   * if one was picked when it started; the first edge of a face waiting
   * for the one across from it; and the face laid last, which the next one
   * goes beside.
   */
  let ribbon:
    | {
        surface: number | null;
        was: "blocks" | "geometry";
        first: number | null;
        face: number | null;
      }
    | undefined;

  /**
   * Start, or stop, laying a ribbon of faces between edges.
   *
   * Four clicks a face is slow along a row. Two edges are two sides of a
   * face already, so the first face is two clicks: an edge, and the edge
   * across from it. After that the ribbon knows its way: a click on the
   * edge that runs on from the last face, along either side, lays the next
   * face, the edge across from it found — one click a face, until Esc. A
   * click on an edge that does not touch the last face starts again from it.
   */
  function layRibbon() {
    if (ribbon) {
      stopRibbon("ribbon done");
      return;
    }
    if (laying) stopLaying(undefined);
    const picked = viewer.geomSelection;
    const surface =
      picked.length === 1 && picked[0].dim === 2 ? picked[0].tag : null;
    // Aimed at the blocks for the duration: it is their edges that answer.
    const was = viewer.aimedAtGeometry ? "geometry" : "blocks";
    ribbon = { surface, was, first: null, face: null };
    setPicking("blocks");
    say(
      (surface === null ? "ribbon" : `ribbon on surface ${surface}`) +
        ": click an edge, then the edge across from it — Esc ends",
    );
  }

  /** Light the edge a face is waiting on, and only that one. */
  function lightRibbonEdge(edge: number | null) {
    const sheet = edge === null ? null : kernel.sheet(edge);
    const lit = sheet?.ok ? sheet.edges.filter((e) => e.id === edge) : [];
    viewer.showSheet(lit);
  }

  function stopRibbon(why?: string) {
    const was = ribbon?.was;
    ribbon = undefined;
    lightRibbonEdge(null);
    if (was) setPicking(was);
    if (why) say(why);
  }

  /** The face a reply says it laid. */
  function laidFace(message: string): number | null {
    const m = /face (\d+) laid/.exec(message);
    return m ? Number(m[1]) : null;
  }

  /** One click of the ribbon: a face's first edge, its second, or the
   *  edge the next face starts from. */
  async function ribbonEdge(x: number, y: number) {
    if (!ribbon) return;
    const edge = viewer.pickEdge(x, y);
    if (edge === null) {
      say("no edge there — click one of the blocking's edges, Esc ends");
      return;
    }
    const on = ribbon.surface === null ? {} : { surface: ribbon.surface };
    if (ribbon.face !== null && ribbon.first === null) {
      const reply = await send({
        op: "add_face_along",
        edge,
        face: ribbon.face,
        ...on,
      });
      if (!ribbon) return;
      if (reply.ok) {
        ribbon.face = laidFace(reply.message);
        message = `${reply.message} — the next edge along, or Esc`;
        await refresh();
        return;
      }
      if (!/does not run on from a corner/.test(reply.message)) {
        say(reply.message);
        return;
      }
      // Not next to the last face: a new ribbon, from this edge.
      ribbon.face = null;
    }
    if (ribbon.first === null || ribbon.first === edge) {
      ribbon.first = edge;
      lightRibbonEdge(edge);
      say(`from edge ${edge} — click the edge across from it`);
      return;
    }
    const reply = await send({
      op: "add_face_between",
      edges: [ribbon.first, edge],
      ...on,
    });
    if (!ribbon) return;
    if (!reply.ok) {
      say(reply.message);
      return;
    }
    ribbon.first = null;
    ribbon.face = laidFace(reply.message);
    lightRibbonEdge(null);
    message = `${reply.message} — now the next edge along either side, or Esc`;
    await refresh();
  }

  async function faceOnSurface() {
    const picked = viewer.geomSelection;
    const surface = picked.find((s) => s.dim === 2);
    if (picked.length !== 1 || surface === undefined) {
      say(
        picked.length === 0
          ? "pick a surface first — press M and click one"
          : "one surface at a time: a quadrangle is laid on one",
      );
      return;
    }
    const reply = await send({ op: "face_on_surface", surface: surface.tag });
    message = reply.message;
    if (reply.ok) viewer.selectGeom([]);
    showVerbs();
    // Not framed: the face is laid on the geometry, which is already in
    // view — that is how it was picked.
    await refresh();
  }

  /** Block each picked surface along its cross field: its singularities,
   *  the lines of the field from them, and the quadrangles those cut it
   *  into, each laid as a face — one step of undo a surface. */
  async function frameFieldBlocking() {
    const surfaces = viewer.geomSelection.filter((s) => s.dim === 2);
    if (surfaces.length === 0) {
      say("pick a surface first — press M and click one");
      return;
    }
    const said: string[] = [];
    let laid = false;
    for (const s of surfaces) {
      const reply = await send({ op: "frame_field_blocking", surface: s.tag });
      said.push(reply.message);
      laid ||= reply.ok;
    }
    message = said.join(" · ");
    if (laid) viewer.selectGeom([]);
    showVerbs();
    await refresh();
  }

  /** The surface whose cross field is shown, if one is. */
  let crossFieldOf: number | null = null;

  /** Show the cross field of the picked surface, or, asked again for the
   *  same one or with none picked, stop showing it. */
  async function toggleCrossField() {
    const surface = viewer.geomSelection.find((s) => s.dim === 2);
    const wanted =
      surface !== undefined && surface.tag !== crossFieldOf
        ? surface.tag
        : null;
    const reply = await send(
      wanted === null
        ? { op: "show_cross_field" }
        : { op: "show_cross_field", surface: wanted },
    );
    if (reply.ok) crossFieldOf = wanted;
    after(reply);
  }

  /**
   * Smooth the blocking: every block towards a cube — square corners, even
   * spacing — as far as what the nodes follow allows; or, with the other
   * smoother picked, each node towards the middle of its neighbours.
   *
   * How many passes, how far each one goes and which smoother are in the
   * settings panel, sent with the command rather than kept by the kernel.
   */
  async function smooth() {
    const reply = await send({
      op: "smooth",
      rounds: prefs.smooth.rounds,
      share: prefs.smooth.share,
      method: prefs.smooth.method,
    });
    message = reply.message;
    // Not framed: the model is where it was, only tidier.
    await refresh();
  }

  /**
   * Smooth the mesh: its nodes, not the blocking's — every hexahedron
   * towards a cube, the nodes on the model sliding along it. Same two
   * sliders as smoothing the blocks.
   *
   * In slices, a frame apart: a mesh of thirty thousand nodes takes half a
   * minute or more, and the page stays the user's meanwhile — the readout
   * says how far it has got, the mesh is drawn again after every round,
   * and Esc stops it at the end of the round under way. Each slice is
   * sized to take a few hundredths of a second, whatever the machine.
   *
   * The blocking stays as it is, so meshing again starts over; undo puts
   * the mesh back as it was.
   */
  let smoothingMesh = false;
  async function smoothMesh() {
    if (smoothingMesh) return;
    if (kernel.stats().mesh.nodes === undefined) {
      say("there is no mesh to smooth — E meshes the blocks");
      return;
    }
    let reply = await send({
      op: "smooth_mesh",
      rounds: prefs.smooth.rounds,
      share: prefs.smooth.share,
      stepwise: true,
    });
    if (!reply.ok) {
      message = reply.message;
      await refresh();
      return;
    }
    say(`${reply.message} — Esc stops it`);
    reply = await stepMeshSmoothing(reply);
    // Said only when this is what ended it: another command ends it too,
    // and that one has said its own piece.
    if (reply.script) message = reply.message;
    await refresh();
  }

  /**
   * Run the mesh smoothing set up stepwise to its end, a slice a frame:
   * for the key, and for a script's `gecko.smooth_mesh`, which waits on
   * it. Answers the last slice's reply.
   */
  async function stepMeshSmoothing(reply: Reply): Promise<Reply> {
    smoothingMesh = true;
    let budget = 200;
    let generation = kernel.stats().mesh.generation;
    try {
      for (;;) {
        await yieldToPage();
        const started = performance.now();
        reply = await send({ op: "smooth_mesh_step", budget });
        const took = Math.max(performance.now() - started, 1);
        // Towards a slice of SLICE_MS, but no more than twice the last:
        // nodes on the model cost several times what nodes inside do, and
        // a budget sized on a run of the cheap ones held the page for half
        // a second when it reached the dear ones.
        budget = Math.round(
          Math.min(
            Math.max((budget * SLICE_MS) / took, 20),
            budget * 2,
            100000,
          ),
        );
        const mesh = kernel.stats().mesh;
        if (!mesh.smoothing) break;
        say(`${reply.message} — Esc stops it after this round`);
        if (mesh.generation !== generation) {
          generation = mesh.generation;
          await refresh();
          say(`${reply.message} — Esc stops it after this round`);
        }
      }
    } finally {
      smoothingMesh = false;
    }
    return reply;
  }

  /** Stop the smoothing of the mesh under way, at the end of its round. */
  function stopSmoothingMesh() {
    void send({ op: "smooth_mesh_stop" });
    say("the smoothing stops at the end of this round…");
  }

  /**
   * The picked nodes, or else the lit edge, or else the picked faces, onto
   * the picked entities.
   *
   * Several entities of one dimension are taken as one: an edge running
   * along two curves, a face lying across two surfaces, or the end of such
   * an edge sliding along both. The kernel names them once and refuses a
   * cell whose boundary does not allow it, saying why.
   */
  async function attach() {
    const picked = viewer.geomSelection;
    const nodes = viewer.selectedNodes;
    const edge = viewer.selectedEdge;
    const faces = [...new Set(viewer.selection.map((p) => p.face))];
    const what =
      nodes.length > 0
        ? "nodes"
        : edge !== null
          ? "edge"
          : faces.length
            ? "faces"
            : null;
    if (what === null) {
      say("pick what to put on it first — nodes, an edge, or faces");
      return;
    }
    if (picked.length === 0) {
      say(
        "pick what to put them on — press M and click a curve, a surface or a corner",
      );
      return;
    }
    const dim = picked[0].dim;
    if (picked.some((s) => s.dim !== dim)) {
      say("one kind of entity at a time: curves, or surfaces, or a corner");
      return;
    }
    const tags = picked.map((s) => s.tag);
    const on = { dim, tag: tags.length === 1 ? tags[0] : tags };
    const reply = await send(
      what === "nodes"
        ? { op: "classify_node", nodes, on }
        : what === "edge"
          ? { op: "classify_edge", edges: [edge], on }
          : // A face is said to cover what it is put on: its corners and
            // sides go on the rim, in the same gesture.
            { op: "classify_face", faces, on, down: true },
    );
    if (reply.ok) {
      if (what === "nodes") viewer.selectNodes([]);
      else clearSelection();
      viewer.selectGeom([]);
    }
    // After the letting go, which has its own word to say about an empty
    // selection: what was done is the news.
    message = reply.message;
    await refresh();
  }

  /**
   * Lock the selected nodes, or let them go.
   *
   * On the selection rather than on a drag, because freezing is a thing
   * you say about a node and dragging is a thing you do to one — and a
   * frozen node cannot be dragged at all, so the gesture would have
   * nothing to attach to.
   */
  async function freezeNode() {
    const nodes = viewer.selectedNodes;
    if (nodes.length === 0) {
      say("pick a node first — click one");
      return;
    }
    // Thawed unless every one of them is frozen, so a mixed selection has
    // an obvious answer: the key makes them agree, and agree the way most
    // of a gesture is meant.
    const all = nodes.every((n) => viewer.nodeState(n)?.frozen);
    const reply = await send({ op: "freeze_node", nodes, frozen: !all });
    message = reply.message;
    await refresh();
  }

  /**
   * Take the picked nodes off the geometry, or else the lit edge, or else
   * the picked faces — the same order `A` reads the selection in.
   *
   * A node stays where it is and may now go anywhere. An edge or a face is
   * **kept** on nothing: its boundary would otherwise hand straight back
   * what it implies, and taking a cell off the wrong thing is the point.
   * It stays off until `A` puts it somewhere, or `K` decides everything
   * again.
   */
  async function unclassify() {
    const picked = viewer.selectedNodes;
    if (picked.length > 0) {
      const nodes = picked.filter((n) => viewer.nodeState(n)?.on);
      if (nodes.length === 0) {
        say(
          picked.length === 1
            ? `node ${picked[0]} is on nothing already`
            : "none of them is on anything",
        );
        return;
      }
      const reply = await send({ op: "classify_node", nodes });
      message = reply.message;
      await refresh();
      return;
    }
    const edge = viewer.selectedEdge;
    const faces = [...new Set(viewer.selection.map((p) => p.face))];
    if (edge === null && faces.length === 0) {
      say("pick what to take off first — nodes, an edge, or faces");
      return;
    }
    const reply = await send(
      edge !== null
        ? { op: "classify_edge", edges: [edge] }
        : { op: "classify_face", faces },
    );
    if (reply.ok) clearSelection();
    message = reply.message;
    await refresh();
  }

  async function boxGeometry() {
    // The margin is sent, because it is adjustable: the kernel's constant
    // is what you get when nobody says, and the slider in the settings
    // panel is somebody saying.
    const reply = await send({
      op: "box_geometry",
      surfaces: viewer.surfaceSelection,
      margin: prefs.box.margin,
    });
    message = reply.message;
    // Framed, because the box is almost always bigger than anything that
    // was on screen before it.
    await refresh(reply.ok ? "glide" : false);
  }

  /**
   * Add, remove, or clear.
   *
   * Two is the whole selection, so a third pick starts again rather than
   * being ignored: being stuck with two wrong faces and no way to say so is
   * worse than losing a click.
   */
  function choose(pick: Pick | null) {
    let picked = viewer.selection;
    if (pick === null) {
      picked = [];
      order = order.filter((kind) => kind !== "face");
    } else if (picked.some((p) => p.face === pick.face)) {
      picked = picked.filter((p) => p.face !== pick.face);
      noted("face", false);
    } else {
      picked = [...picked, pick];
      noted("face", true);
    }
    // Faces or blocks, not both: a pillow of the two at once has no one
    // surface to be.
    if (pick !== null && viewer.selectedBlocks.length) {
      viewer.selectBlocks([]);
      order = order.filter((kind) => kind !== "block");
    }

    viewer.select(picked);
    cellVerbs();
    // The block is named as well as the face: it is what remove and pillow
    // both act on, and a click that changes something unnamed is no good.
    // Two is a glue, and which way round it goes decides where the seam
    // lands, so that is still said in full. More than two is a pillow.
    message =
      picked.length === 0
        ? ""
        : picked.length === 1
          ? isPatch(picked[0])
            ? `face ${picked[0].face} of a patch — drag it to raise the whole` +
              ` sheet, Del takes the face`
            : `face ${picked[0].face} (block ${picked[0].block}) selected` +
              ` — hold ⇧ for its chord`
          : picked.length === 2
            ? `faces ${picked[0].face} and ${picked[1].face} will be welded` +
              ` where they meet — or pillow both`
            : `${picked.length} faces — pillow takes them all`;
    $("status").textContent = message;
  }

  /** Which of the verbs on cells the selection allows. No cap: a glue wants
   *  two faces and a pillow as many faces or blocks as you like, so the
   *  selection just grows and each verb says what it can do with it. */
  function cellVerbs() {
    // Attaching takes faces as well as nodes, so it is a verb on cells too.
    showVerbs();
    const faces = viewer.selection.length;
    const blocks = viewer.selectedBlocks.length;
    $<HTMLButtonElement>("glue").disabled = faces !== 2;
    $<HTMLButtonElement>("remove").disabled =
      faces === 0 && blocks === 0 && viewer.selectedEdge === null;
    $<HTMLButtonElement>("pillow").disabled =
      faces === 0 &&
      blocks === 0 &&
      pickedSurfaces().length === 0 &&
      pickedCurves().length === 0;
  }

  /** The surfaces of the geometry picked, by tag: what a fun sheet goes
   *  along. */
  function pickedSurfaces(): number[] {
    return viewer.geomSelection.filter((s) => s.dim === 2).map((s) => s.tag);
  }

  /** The curves of the geometry picked, by tag: what a pair of 3-fun
   *  sheets goes round. */
  function pickedCurves(): number[] {
    return viewer.geomSelection.filter((s) => s.dim === 1).map((s) => s.tag);
  }

  /**
   * Add a block to the selection, or take it back out.
   *
   * A block is picked on the blocks layer, as a face is on the faces layer:
   * whichever is drawn under the pointer. Picking one lets go of any faces.
   */
  function chooseBlock(block: number) {
    let blocks = viewer.selectedBlocks;
    if (blocks.includes(block)) {
      blocks = blocks.filter((b) => b !== block);
      noted("block", false);
    } else {
      blocks = [...blocks, block];
      noted("block", true);
    }
    if (viewer.selection.length) {
      viewer.select([]);
      order = order.filter((kind) => kind !== "face");
    }
    viewer.selectBlocks(blocks);
    cellVerbs();
    message =
      blocks.length === 0
        ? ""
        : blocks.length === 1
          ? `block ${blocks[0]} selected — Del takes it, P pillows round it`
          : `${blocks.length} blocks selected — Del takes them, P pillows round them`;
    $("status").textContent = message;
  }

  /**
   * The one selected face, or nothing — with a word about why.
   *
   * A chord is named by one face. Two faces are a glue and several are a
   * pillow, so there is no sensible reading of "the chord of these", and
   * guessing at the first one would act on something nobody pointed at.
   */
  function soleFace(): { face: number; block: number } | null {
    const picked = viewer.selection;
    if (picked.length === 0) {
      say("select a face first — click one");
      return null;
    }
    if (picked.length > 1) {
      say(
        `a chord runs through one face — ${picked.length} are selected, Esc clears them`,
      );
      return null;
    }
    return { face: picked[0].face, block: picked[0].block };
  }

  /**
   * Light up the chord through the selected face, while ⇧ is held.
   *
   * One preview for both chord operations: what `⇧Del` would take away and
   * what `⇧P` would wrap are the same thread, and the faces it crosses drawn
   * as a ladder of slices is the whole of it. Held rather than toggled,
   * because it answers a question asked in passing.
   *
   * A lit sheet is left alone. It is already showing what a cut would touch,
   * and two threads lit at once would say neither.
   */
  function showChord(on: boolean) {
    if (viewer.selectedEdge !== null) return;
    const picked = viewer.selection;
    if (picked.length !== 1) return;
    if (!on) {
      viewer.showSheet([]);
      return;
    }
    const chord = kernel.chord(picked[0].face, picked[0].block);
    if (!chord.ok) {
      say(chord.error);
      return;
    }
    viewer.showSheet(chord.edges);
    say(
      `chord through face ${picked[0].face} — ${chord.blocks}` +
        ` block${chord.blocks === 1 ? "" : "s"}:` +
        ` ⇧Del takes it out, ⇧P wraps it in an o-grid`,
    );
  }

  /** Take out every block the chord through the selected face crosses. */
  async function removeChord() {
    const pick = soleFace();
    if (!pick) return;
    const reply = await send({
      op: "remove_chord",
      face: pick.face,
      block: pick.block,
    });
    clearSelection();
    message = reply.message;
    // Not framed: taking something away is no reason to move the camera.
    await refresh();
  }

  /**
   * Collapse the chord through the face two selected nodes are opposite
   * corners of, along that diagonal: the column of blocks flattens and
   * goes, and the blocks either side are glued face to face.
   */
  async function collapseChord() {
    const nodes = viewer.selectedNodes;
    if (nodes.length !== 2) {
      say("pick two opposite corners of a face — two nodes — then ⇧C");
      return;
    }
    const reply = await send({
      op: "collapse_chord",
      a: nodes[0],
      b: nodes[1],
    });
    if (reply.ok) clearSelection();
    message = reply.message;
    await refresh();
  }

  /** Lay an o-grid all along that chord. */
  async function pillowChord() {
    const pick = soleFace();
    if (!pick) return;
    const reply = await send({
      op: "pillow_chord",
      face: pick.face,
      block: pick.block,
    });
    // Every face of the chord is a different cell now, and the lit wire was
    // drawn from the names it had.
    clearSelection();
    message = reply.message;
    // Not framed: the model's surface is where it was, which is the point.
    await refresh();
  }

  async function pillowSelection() {
    const picked = viewer.selection;
    const blocks = viewer.selectedBlocks;
    // Surfaces of the geometry and nothing of the blocking: a fun sheet,
    // the layer along every face on them, parallel to them — and on
    // through the blocks where it cannot end on the surfaces' border.
    // Curves: a pair of 3-fun sheets round them. Both: the kernel says
    // which it wants.
    const surfaces = pickedSurfaces();
    const curves = pickedCurves();
    if (
      !picked.length &&
      !blocks.length &&
      (surfaces.length || curves.length)
    ) {
      const reply = await send({ op: "fun_sheet", surfaces, curves });
      if (reply.ok) viewer.selectGeom([]);
      message = reply.message;
      await refresh();
      return;
    }
    if (!picked.length && !blocks.length) return;
    // Blocks: the layer goes round them, towards them. Faces: the side of
    // the first one, as it was clicked, and the kernel carries that side
    // across the rest — which side each of the others was clicked from is
    // a matter of where the camera was.
    const reply = await send(
      blocks.length
        ? { op: "pillow_blocks", blocks, outer: prefs.pillow.outer }
        : {
            op: "pillow",
            faces: picked.map((p, n) =>
              n === 0 ? { face: p.face, block: p.block } : { face: p.face },
            ),
          },
    );
    // Refused, with a pillow surface that would pass: that one is selected
    // instead, so that P again takes it. Nothing was changed, so there is
    // nothing to redraw, and the names in the offer are still good.
    if (!reply.ok && reply.offer?.length) {
      clearSelection();
      for (const f of reply.offer) choose(f);
      message = `${reply.message} — selected: P pillows them`;
      $("status").textContent = message;
      return;
    }
    // Every one of those faces is a different cell now.
    clearSelection();
    message = reply.message;
    // Not framed: the model's surface is exactly where it was, which is the
    // point of the operation.
    await refresh();
  }

  async function glueSelection() {
    const [first, second] = viewer.selection;
    if (first === undefined || second === undefined) return;
    const reply = await send({
      op: "glue_faces",
      first: first.face,
      second: second.face,
    });
    // Whatever happened, those two names mean something else now — or
    // nothing at all. Keeping them selected would leave the panel offering to
    // glue a face that no longer exists. Clearing resets the message, so the
    // outcome is said after.
    choose(null);
    message = reply.message;
    // Deliberately not framed. `viewChanged` says the bytes are stale, which
    // is a different question from whether the camera should move — and
    // welding two blocks you are already looking at is no reason to move it.
    await refresh();
  }

  /**
   * Take away whatever is selected.
   *
   * A lit sheet means the whole layer; otherwise the block the first pick
   * landed on. Not the face's block in general — once two blocks are glued
   * a face has one on each side — but the pick knows which side it hit.
   */
  async function removeSelection() {
    // While a slab is being laid, ⌫ takes back the last corner. Nothing is
    // in the model yet, so there is nothing else it could mean.
    if (laying) {
      unlayCorner();
      return;
    }
    const edge = viewer.selectedEdge;
    const [first] = viewer.selection;
    const blocks = viewer.selectedBlocks;
    // A face of a block is not the block: that is picked on the blocks
    // layer, and taking one away because one of its faces was picked would
    // take what nobody pointed at.
    if (edge === null && !blocks.length && first && !isPatch(first)) {
      say(
        "a face of a block stays with it — show the blocks and pick the block to take it",
      );
      return;
    }
    // Every face of a patch picked, not the first alone; one step.
    const patches = [
      ...new Set(viewer.selection.filter((p) => isPatch(p)).map((p) => p.face)),
    ];
    const command =
      edge !== null
        ? { op: "remove_sheet", edge }
        : blocks.length
          ? { op: "remove_blocks", blocks }
          : patches.length > 1
            ? { op: "remove_faces", faces: patches }
            : first === undefined
              ? null
              : { op: "remove_face", face: first.face };
    if (!command) return;
    const reply = await send(command);
    clearSelection();
    message = reply.message;
    // Not framed: taking something away is no reason to move the camera.
    await refresh();
  }

  /**
   * Take out the lit sheet and leave the gap it was in.
   *
   * The other removal closes behind itself, which is what you want nine
   * times in ten and is what Del does. This one leaves the two walls the
   * layer was between exactly where they are: the model keeps its shape
   * and gains a slot, which is where a crack, a seal or a second part
   * goes. A layer closed over is a layer you have to cut again to get one.
   */
  async function slotSheet() {
    const edge = viewer.selectedEdge;
    if (edge === null) {
      say("light a sheet first — click an edge");
      return;
    }
    const reply = await send({ op: "remove_sheet", edge, close: false });
    clearSelection();
    message = reply.message;
    // Not framed: taking something away is no reason to move the camera.
    await refresh();
  }

  /**
   * Open a gmsh surface mesh as the geometry.
   *
   * The file is read **here** and its contents go into the command. A
   * browser has no path to hand the kernel, and the one command set has to
   * be the one both modes can send — so there is no path anywhere in it,
   * not even in the station where there would be a filesystem to name.
   */
  function openGeometry() {
    $<HTMLInputElement>("msh").click();
  }

  /**
   * Run a script, from nothing.
   *
   * The session is **reset** first: a script describes a session from an
   * empty one — it starts by making a cube or opening a geometry — and run
   * on top of a model it would describe something else entirely. One
   * command, so one step of undo takes the whole replay back if it was the
   * wrong file.
   *
   * The console is opened because that is where a script talks: its prints
   * go there, and so does the line it stopped on if it stopped.
   */
  async function replay(name: string, source: string) {
    await showConsole(true);
    if (!lua) return;
    say(`replaying ${name}…`);
    const reply = await send({ op: "reset" });
    message = reply.message;
    clearSelection();
    echo("did", `${name} — the session was emptied first`);
    await runLua(source);
    // `runLua` says what went wrong in the console; the readout says
    // whether there is anything to look at.
    const stats = kernel.stats();
    say(
      `${name}: ${stats.blocks} block${stats.blocks === 1 ? "" : "s"}` +
        `${stats.geometry.surfaces === undefined ? "" : " and a geometry"}`,
    );
    await refresh("glide");
  }

  /** A geometry: a gmsh `.msh`, faceted, or a `.gcad`, exact — told apart
   *  by the extension, which is how the kernel's two commands differ. */
  async function loadGeometry(name: string, text: string) {
    say(`reading ${name}…`);
    const reply = await send(
      name.toLowerCase().endsWith(".gcad")
        ? { op: "load_cad", gcad: text, name }
        : { op: "load_geometry", msh: text, name },
    );
    message = reply.message;
    // Framed: a geometry you have just opened is the thing to look at, and
    // it may be nowhere near where the camera was pointing.
    await refresh("glide");
  }

  /** A block structure saved by "save blocking": in place of the one
   *  there is, over whatever geometry is loaded, on nothing. */
  async function loadBlocking(name: string, text: string) {
    say(`reading ${name}…`);
    const reply = await send({ op: "load_blocking", gblock: text, name });
    message = reply.message;
    clearSelection();
    await refresh("glide");
  }

  $("msh").addEventListener("change", async (e) => {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    // Cleared whatever happens, so opening the same file twice in a row
    // still fires a change event the second time.
    input.value = "";
    if (!file) return;
    try {
      const text = await file.text();
      // Kept as well as loaded or run: from now on a script can open it by
      // name, which is the only way a page on a static host has of opening
      // a file at all.
      files.keep(file.name, text);
      // The extension decides. A `.msh` or a `.gcad` is a model to work
      // on, a `.lua` is a session to replay — the same button, because
      // "open" is the same question either way.
      if (file.name.toLowerCase().endsWith(".lua"))
        await replay(file.name, text);
      else if (file.name.toLowerCase().endsWith(".gblock"))
        await loadBlocking(file.name, text);
      else await loadGeometry(file.name, text);
    } catch (problem) {
      say(`could not read ${file.name}: ${problem}`);
    }
  });

  /**
   * Files dropped on the window are kept, by name.
   *
   * The answer to "how do I open a file from a script here": hand it to
   * the page first. A browser cannot be given a path, and the picker that
   * could ask for one is asynchronous — Lua asks for a file in the middle
   * of a loop and cannot wait. A file that is already here needs no
   * waiting.
   *
   * A single `.msh` or `.gcad` is also opened as the geometry, because
   * that is plainly what dropping one means.
   */
  async function takeFiles(dropped: File[]) {
    if (dropped.length === 0) return;
    const names: string[] = [];
    for (const file of dropped) {
      try {
        files.keep(file.name, await file.text());
        names.push(file.name);
      } catch (problem) {
        say(`could not read ${file.name}: ${problem}`);
        return;
      }
    }
    const only = dropped.length === 1 ? dropped[0] : undefined;
    if (only && /\.(msh|gcad)$/i.test(only.name)) {
      await loadGeometry(only.name, await only.text());
      return;
    }
    if (only && /\.gblock$/i.test(only.name)) {
      await loadBlocking(only.name, await only.text());
      return;
    }
    // A script among them is run, and the rest are already kept — which is
    // how a script that opens a `.msh` by name finds it: drop both.
    const script = dropped.find((file) =>
      file.name.toLowerCase().endsWith(".lua"),
    );
    if (script) {
      await replay(script.name, await script.text());
      return;
    }
    message =
      `${names.join(", ")} ready — a script can open ` +
      `${names.length === 1 ? "it" : "them"} by name`;
    $("status").textContent = message;
  }

  for (const kind of ["dragenter", "dragover"]) {
    window.addEventListener(kind, (e) => {
      e.preventDefault();
      document.body.dataset.dropping = "1";
    });
  }
  for (const kind of ["dragleave", "drop"]) {
    window.addEventListener(kind, () => delete document.body.dataset.dropping);
  }
  window.addEventListener("drop", (e) => {
    const dropped = [...((e as DragEvent).dataTransfer?.files ?? [])];
    if (dropped.length === 0) return;
    e.preventDefault();
    void takeFiles(dropped);
  });

  /** Put everything back in view. Camera state, so it never goes near the
   *  kernel: in station mode two tabs on one session each have their own. */
  function recenter() {
    viewer.frameAll();
    say("view recentered");
  }

  /**
   * Every command the interface sends, in one place.
   *
   * The kernel hands back the line of Lua that would have made it, and
   * this is where that line reaches the console — so what you did with the
   * mouse and what you typed end up in the same history, in order.
   */
  async function send(command: Record<string, unknown>) {
    const reply = kernel.apply(command);
    if (reply.script) echo("did", reply.script);
    return reply;
  }

  // --- the console ---------------------------------------------------------
  /** Started the first time it is opened: the interpreter is two thirds of
   *  a megabyte, and a page nobody scripts should not pay for it. */
  let lua: Interpreter | undefined;
  const typed: string[] = [];
  let walking = 0;

  function echo(kind: "said" | "did" | "was" | "bad", text: string) {
    if (!text) return;
    const line = document.createElement("p");
    line.className = kind;
    line.textContent = (kind === "said" ? "> " : "") + text;
    $("console-out").append(line);
    $("console-out").scrollTop = $("console-out").scrollHeight;
  }

  async function showConsole(open: boolean) {
    document.body.classList.toggle("console-open", open);
    $("console-open").setAttribute("aria-pressed", String(open));
    if (!open) return;
    $("console-in").focus();
    if (lua) return;
    const direct = kernel.direct;
    if (!direct) {
      echo("bad", "the console needs the kernel in this tab");
      return;
    }
    echo("did", "loading Lua…");
    // Files, when the page was served by `gecko` on this machine; a
    // download when it was not.
    lua = await Interpreter.open(direct, files);
    echo(
      "did",
      "ready — gecko.stats() to look, gecko.script() for the history",
    );
  }

  // --- completion, and what a function does ------------------------------

  /** What each function said of itself, asked once: `gecko.help` does not
   *  change while the page is open. */
  const helpSaid = new Map<string, Described | null>();
  /** What Tab last offered, shown until the line changes. */
  let choices: string[] = [];

  function helpFor(name: string): Described | null {
    if (!lua) return null;
    if (!helpSaid.has(name)) {
      const answer = lua.run(`gecko.help(${JSON.stringify(name)})`);
      helpSaid.set(
        name,
        answer.ok && answer.value !== undefined
          ? described(answer.value)
          : null,
      );
    }
    return helpSaid.get(name) ?? null;
  }

  /** Text with its `code` in backticks set as code. */
  function withCode(text: string): DocumentFragment {
    const out = document.createDocumentFragment();
    text.split("`").forEach((piece, k) => {
      if (!piece) return;
      if (k % 2 === 1) {
        const code = document.createElement("code");
        code.textContent = piece;
        out.append(code);
      } else out.append(piece);
    });
    return out;
  }

  /** Put `rest` where the cursor is, and carry on from after it. */
  function insertAtCursor(field: HTMLTextAreaElement, rest: string) {
    const at = field.selectionStart;
    field.value =
      field.value.slice(0, at) + rest + field.value.slice(field.selectionEnd);
    field.selectionStart = field.selectionEnd = at + rest.length;
  }

  /** The hint under the line: the choices Tab offered, and what the
   *  function the cursor is about does. Hidden when it has nothing. */
  function showHint() {
    const field = $<HTMLTextAreaElement>("console-in");
    const hint = $("console-hint");
    hint.replaceChildren();
    if (choices.length > 1) {
      const row = document.createElement("div");
      row.className = "choices";
      for (const choice of choices) {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = choice;
        button.addEventListener("mousedown", (e) => e.preventDefault());
        button.addEventListener("click", () => {
          const word = wordAt(field.value.slice(0, field.selectionStart));
          insertAtCursor(field, choice.slice(word?.prefix.length ?? 0));
          choices = [];
          showHint();
          field.focus();
        });
        row.append(button);
      }
      hint.append(row);
    }
    const name = calledHere(field.value.slice(0, field.selectionStart));
    const said = name ? helpFor(name) : null;
    if (said) {
      const call = document.createElement("div");
      call.className = "call";
      call.textContent = said.call;
      const what = document.createElement("div");
      what.className = "what";
      what.append(withCode(said.what), " ");
      const link = document.createElement("a");
      link.href = said.link;
      link.target = "_blank";
      link.rel = "noopener";
      link.textContent = "guide ↗";
      what.append(link);
      hint.append(call, what);
    }
    hint.hidden = hint.childElementCount === 0;
  }

  /** Tab: the word at the cursor taken as far as every name it could be
   *  agrees, and the names listed when there is more than one. */
  function complete(field: HTMLTextAreaElement) {
    const word = wordAt(field.value.slice(0, field.selectionStart));
    if (!lua || !word) {
      // Nothing to complete: Tab indents, as in any editor.
      insertAtCursor(field, "  ");
      return;
    }
    const answer = lua.run(completionChunk(word.path, word.prefix));
    const names = answer.ok && answer.value ? answer.value.split("\n") : [];
    if (names.length === 0) {
      choices = [];
      showHint();
      return;
    }
    insertAtCursor(field, commonPrefix(names).slice(word.prefix.length));
    choices = names.length > 1 ? names : [];
    showHint();
  }

  /** Run what was typed, and show what came of it. */
  async function runLua(source: string) {
    if (!source.trim() || !lua) return;
    typed.push(source);
    walking = typed.length;
    echo("said", source);
    let answer: Answer = lua.run(source);
    // A script that smooths the mesh waits while the page runs the
    // smoothing a slice at a time, drawing as it goes, and then goes on.
    while (answer.ok && answer.pending === "smooth_mesh") {
      if (answer.out) echo("was", answer.out.replace(/\n$/, ""));
      await refresh();
      say("the script smooths the mesh — Esc stops it");
      const reply = await stepMeshSmoothing({
        ok: true,
        message: "the script smooths the mesh",
        viewChanged: true,
      });
      answer = lua.goOn(reply.message ?? "");
    }
    if (answer.out) echo("was", answer.out.replace(/\n$/, ""));
    if (answer.ok) {
      if (answer.value !== undefined) echo("was", answer.value);
    } else {
      echo("bad", answer.error ?? "it went wrong");
    }
    // A script is any number of commands; the scene catches up once, at
    // the end of it.
    await refresh();
  }

  /** Say something in the readout. */
  function say(what: string) {
    message = what;
    $("status").textContent = what;
  }

  /** `frame` is how the camera should get there, not whether the bytes are
   *  stale — they always are by the time this is called. */
  /**
   * A redraw for a command that moved nodes and made nothing.
   *
   * Answers **false** when it cannot be trusted — a different set of nodes,
   * or an origin that has shifted — and the caller falls back to the whole
   * view. Everything it leaves alone is something a move cannot change: the
   * edges and quadrangles the viewer holds, which cells there are, how they
   * are grouped, and which components are patches.
   *
   * What this is worth: a whole view is the kernel walking every block's
   * faces and the page rebuilding every mesh from the result. At five
   * hundred blocks that was most of a second between letting go of a node
   * and seeing where it landed.
   */
  async function refreshNodes(): Promise<boolean> {
    if (!viewer.applyNodes(decodeNodes(await kernel.nodes()))) return false;
    const stats = await kernel.stats();
    // The mesh, which an edit throws away: the number counts the discards
    // as well as the builds, so this is how a stale picture goes.
    if (stats.mesh.generation !== meshDrawn) {
      meshDrawn = stats.mesh.generation;
      viewer.setMesh(stats.mesh.nodes === undefined ? null : meshView());
      refreshQuality();
    }
    // The counts in the status line are the same ones; the history is not,
    // and neither is the line itself — a gesture says what it did.
    showVerbs();
    showHistory(stats);
    $("status").textContent = message;
    revision++;
    return true;
  }

  /**
   * The control nets asked for, of the curved cells: the polygon of each
   * edge, the grid of each face's patch, the lattice of each block's
   * volume — each a line through its control points and a dot at each.
   * Nothing at degree 1, where there is nothing curved to have a net.
   */
  function drawNets(degree = kernel.stats().degree) {
    const want = (id: string) => $<HTMLInputElement>(id).checked;
    const nets: { lines: number[][]; points: number[]; color: string }[] = [];
    // The control points inside the cells on nothing, which a hand may
    // move: the others belong to the cells round them, or to the geometry.
    const handles: ControlHandle[] = [];
    if (degree > 1) {
      if (want("net-edges")) {
        const edges = kernel.edgeCurves()?.edges ?? [];
        const lines = edges.map((e) => e.control.flat());
        nets.push({ lines, points: lines.flat(), color: NET_COLORS.edges });
        for (const e of edges) {
          if (!e.free) continue;
          for (let k = 1; k + 1 < e.control.length; k++)
            handles.push({
              cell: "edge",
              id: e.edge,
              index: [k],
              at: e.control[k],
            });
        }
      }
      if (want("net-faces")) {
        const lines: number[][] = [];
        const points: number[] = [];
        for (const f of kernel.facePatches()?.faces ?? []) {
          const [nu, nv] = f.counts;
          const at = (i: number, j: number) => f.control[i * nv + j];
          for (let i = 0; i < nu; i++)
            lines.push(Array.from({ length: nv }, (_, j) => at(i, j)).flat());
          for (let j = 0; j < nv; j++)
            lines.push(Array.from({ length: nu }, (_, i) => at(i, j)).flat());
          points.push(...f.control.flat());
          if (!f.free) continue;
          for (let i = 1; i + 1 < nu; i++)
            for (let j = 1; j + 1 < nv; j++)
              handles.push({
                cell: "face",
                id: f.face,
                index: [i, j],
                at: at(i, j),
              });
        }
        nets.push({ lines, points, color: NET_COLORS.faces });
      }
      if (want("net-blocks")) {
        const lines: number[][] = [];
        const points: number[] = [];
        for (const b of kernel.blockVolumes()?.blocks ?? []) {
          const [n0, n1, n2] = b.counts;
          const at = (i: number, j: number, k: number) =>
            b.control[(i * n1 + j) * n2 + k];
          for (let j = 0; j < n1; j++)
            for (let k = 0; k < n2; k++)
              lines.push(
                Array.from({ length: n0 }, (_, i) => at(i, j, k)).flat(),
              );
          for (let i = 0; i < n0; i++)
            for (let k = 0; k < n2; k++)
              lines.push(
                Array.from({ length: n1 }, (_, j) => at(i, j, k)).flat(),
              );
          for (let i = 0; i < n0; i++)
            for (let j = 0; j < n1; j++)
              lines.push(
                Array.from({ length: n2 }, (_, k) => at(i, j, k)).flat(),
              );
          points.push(...b.control.flat());
          for (let i = 1; i + 1 < n0; i++)
            for (let j = 1; j + 1 < n1; j++)
              for (let k = 1; k + 1 < n2; k++)
                handles.push({
                  cell: "block",
                  id: b.block,
                  index: [i, j, k],
                  at: at(i, j, k),
                });
        }
        nets.push({ lines, points, color: NET_COLORS.blocks });
      }
    }
    viewer.showNets(nets, handles);
  }

  // --- a control point taken by hand ---------------------------------------
  //
  // Ahead of every other press: a dot of a drawn net is a thing to drag,
  // and nothing else gets the gesture. Dragged in the plane that faces the
  // camera; let go, it is one `move_control` — one step of undo.
  let controlDrag = false;
  canvas.addEventListener(
    "pointerdown",
    (e) => {
      if (e.button !== 0 || e.shiftKey) return;
      const at = viewer.controlAt(e.offsetX, e.offsetY);
      if (at === null) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      controlDrag = true;
      canvas.setPointerCapture(e.pointerId);
      viewer.suspendCamera();
      viewer.beginControlDrag(at, e.offsetX, e.offsetY);
    },
    { capture: true },
  );
  canvas.addEventListener(
    "pointermove",
    (e) => {
      if (!controlDrag) return;
      e.stopImmediatePropagation();
      const to = viewer.dragControlTo(e.offsetX, e.offsetY);
      if (to)
        say(`control point to (${to.map((x) => x.toFixed(3)).join(", ")})`);
    },
    { capture: true },
  );
  canvas.addEventListener(
    "pointerup",
    async (e) => {
      if (!controlDrag) return;
      e.stopImmediatePropagation();
      controlDrag = false;
      canvas.releasePointerCapture(e.pointerId);
      viewer.resumeCamera();
      const h = viewer.endControlDrag();
      if (!h) return;
      const reply = await send({
        op: "move_control",
        cell: h.cell,
        id: h.id,
        index: h.index,
        to: h.at,
      });
      message = reply.message;
      await refresh();
    },
    { capture: true },
  );
  for (const id of ["net-edges", "net-faces", "net-blocks"]) {
    $(id).addEventListener("change", () => drawNets());
  }

  async function refresh(frame: false | "jump" | "glide" = false) {
    const [bytes, stats] = await Promise.all([kernel.view(), kernel.stats()]);
    const view = decodeView(bytes);
    // Whether the scene has been re-centerd under us, decided before the
    // view is handed over: what is drawn after it has to agree with it.
    const recenterd =
      originDrawn === null || view.center.some((c, k) => c !== originDrawn![k]);
    originDrawn = view.center;
    // Curved edges come with the view they belong to, never after it.
    const curved = stats.degree > 1;
    viewer.setView(
      view,
      curved ? kernel.edgeCurves() : null,
      curved ? kernel.facePatches() : null,
    );
    $<HTMLInputElement>("degree").value = String(stats.degree);
    $("degree-n").textContent = String(stats.degree);
    drawNets(stats.degree);
    // Which components are open sheets of faces. Asked once a redraw
    // rather than once a pick: it is a short list, and both the verbs and
    // the status line want it.
    patchIds = new Set(stats.patches === 0 ? [] : kernel.patches());
    // The groups, and what of them is being looked at. The rows come from
    // the kernel every redraw: a cut, a weld or an undo changes how many
    // blocks are in a group without anybody touching the band.
    drawGroups();
    drawPlanes(stats.geometry.generation);
    lookAtGroups();
    restandLayer();
    // Every time: a composite is made by classifying an edge as much as by
    // merging, and a name the status line cannot read is a tag below zero.
    nameComposites(kernel.entities());
    // Only when it has actually changed. The geometry is the big buffer and
    // the one that never moves; re-sending it because a node was dragged is
    // the whole cost this generation number exists to avoid.
    if (recenterd || stats.geometry.generation !== geometryDrawn) {
      // A new geometry shares nothing with the old one, so `setGeometry`
      // lets go of whatever was picked on it. When the only reason for
      // fetching it again is that the scene has been re-centerd, it *is*
      // the same geometry, and dropping a selection over a change of
      // coordinates would lose a click for no reason the reader can see.
      const picked =
        stats.geometry.generation === geometryDrawn ? viewer.geomSelection : [];
      geometryDrawn = stats.geometry.generation;
      viewer.setGeometry(decodeGeometry(kernel.geometry()));
      if (picked.length) viewer.selectGeom(picked);
    }
    // The mesh on the same terms, and for the same reason: it is the big
    // buffer, and the number counts the edits that threw one away as well
    // as the builds, so this is also how a stale picture goes.
    if (recenterd || stats.mesh.generation !== meshDrawn) {
      meshDrawn = stats.mesh.generation;
      viewer.setMesh(stats.mesh.nodes === undefined ? null : meshView());
      refreshQuality();
    }
    // The sheets and chords shown, on the same terms: drawn again when the
    // kernel says they look different, or the scene has moved under them.
    if (recenterd || stats.overlays.generation !== overlaysDrawn) {
      overlaysDrawn = stats.overlays.generation;
      const shown = JSON.parse(kernel.direct.query("overlays", ""));
      viewer.setOverlays(shown.overlays ?? []);
    }
    // After the geometry, not before: framing has to see everything there
    // is to frame.
    if (frame) viewer.frameAll(frame === "jump");
    // Whether there is a mesh, so the button says which way it will go.
    $("mesh").setAttribute(
      "aria-pressed",
      String(stats.mesh.nodes !== undefined),
    );
    // Nothing to aim at, box or classify onto without one.
    const loaded = stats.geometry.surfaces !== undefined;
    for (const id of ["picking", "box", "classify", "merge-smooth"]) {
      $<HTMLButtonElement>(id).disabled = !loaded;
    }
    if (!loaded && viewer.aimedAtGeometry) setPicking("blocks");
    // After the view: a cut can consume a node, and the selection is
    // filtered to what the view still holds as it arrives.
    showVerbs();
    showHistory(stats);
    // One line, out of the way. The counts are what you glance at; the mode
    // matters once, when you are working out which kernel you are talking to.
    $("stats").innerHTML =
      // Which gecko, before what is in it: the counts change every edit
      // and this does not, so it reads as a label rather than as a number
      // you have to keep looking at.
      `<span id="who">gecko-rs <b data-test="version">${kernel.version()}</b></span>` +
      `<span><b data-test="blocks">${stats.blocks}</b> blocks</span>` +
      // Only once there is one: a counter at nought for something nobody
      // has made is a question in the corner of the window.
      (stats.patches === 0
        ? ""
        : `<span><b data-test="patches">${stats.patches}</b> patches</span>`) +
      `<span><b data-test="nodes">${stats.nodes}</b> nodes</span>` +
      `<span><b data-test="edges">${stats.edges}</b> edges</span>` +
      `<span><b data-test="faces">${stats.faces}</b> faces</span>` +
      (stats.geometry.surfaces === undefined
        ? ""
        : `<span><b data-test="geom-surfaces">${stats.geometry.surfaces}</b> surfaces</span>` +
          `<span><b data-test="geom-curves">${stats.geometry.curves}</b> curves</span>` +
          `<span><b data-test="geom-corners">${stats.geometry.corners}</b> corners</span>` +
          // How much of the blocking is on the model, which is the thing
          // you are working towards and so the thing to glance at.
          `<span><b data-test="pinned">${stats.classified.nodes}</b>/` +
          `${stats.nodes} pinned</span>`) +
      (stats.mesh.hexes === undefined
        ? ""
        : `<span><b data-test="mesh-hexes">${stats.mesh.hexes}</b> hexahedra</span>`) +
      (stats.mesh.quads
        ? `<span><b data-test="mesh-quads">${stats.mesh.quads}</b> quadrangles</span>`
        : "") +
      "";
    $("status").textContent = message;
    revision++;
  }

  async function createCube() {
    const stats = kernel.stats();
    const reply = await send({
      op: "create_cube",
      origin: nextOrigin(stats.blocks),
      size: 1,
    });
    message = reply.message;
    // Framed: a new cube is put down beside the others, and a model that
    // grows past the edge of the window is no use. Gliding, so the view does
    // not lurch every time you press the button.
    await refresh("glide");
  }

  /**
   * Take back the last change.
   *
   * The selection goes with it. What is selected is named by number, and a
   * block that no longer exists cannot stay lit — nor can the node a cut
   * made, which after the cut is taken back is a name nothing answers to.
   */
  async function undoLast() {
    const reply = await send({ op: "undo" });
    clearSelection();
    message = reply.message;
    await refresh();
  }

  /**
   * Tell the kernel how many steps to keep.
   *
   * The states live in the kernel — it is the kernel that has the model to
   * copy — so this is the one preference that is not purely this tab's. In
   * the station that means the two tabs on one session share it, last one
   * to move the slider winning, which is the same bargain as every other
   * thing the session holds.
   */
  async function setHistory() {
    await send({ op: "set_history", steps: prefs.history });
    showHistory(kernel.stats());
  }

  /** The undo button is live exactly when there is something to undo. */
  function showHistory(stats: Stats) {
    $<HTMLButtonElement>("undo").disabled = stats.history.back === 0;
  }

  /**
   * Discretise every block, or take the mesh away again.
   *
   * The mesh is the kernel's, not the viewer's: it is built there, kept
   * there until the next edit throws it away, and sent here as its skin —
   * the inside of a mesh being most of it and never seen.
   *
   * A **toggle**, because a mesh that only went away when you happened to
   * edit the blocking was something you could not get rid of: pressing the
   * same key again is the obvious way to ask, and there was nothing else
   * asking for it. The box in the display panel is the other half of the
   * question — that one hides the mesh and keeps it.
   */
  async function mesh() {
    if (kernel.stats().mesh.nodes !== undefined) {
      const reply = await send({ op: "clear_mesh" });
      message = reply.message;
      await refresh();
      return;
    }
    say("meshing…");
    const reply = await send({ op: "mesh", segments: prefs.segments });
    message = reply.message;
    await refresh();
  }

  /**
   * Write the mesh out, as VTK legacy.
   *
   * Meshes first if nothing has been meshed since the last edit, so the
   * file is always of the blocking as it now stands rather than of
   * whatever it looked like when somebody last pressed the other key.
   */
  async function exportMesh() {
    const stats = kernel.stats();
    if (stats.mesh.nodes === undefined) await mesh();
    const file = kernel.vtk();
    if (file === null) {
      say("there is nothing to mesh");
      return;
    }
    saveBlob(
      new Blob([file], { type: "text/plain" }),
      fileName(new Date(), "vtk"),
      document,
    );
    say(`${message} — written out`);
  }

  // --- the chrome ---------------------------------------------------------

  /**
   * Put the interface into the state the preferences describe.
   *
   * Body classes rather than inline styles, so the showing and hiding is the
   * stylesheet's business and can be animated there. `data-chrome` is how the
   * panels learn whether they are floating on a light scene or a dark one.
   */
  function applyChrome() {
    document.body.classList.toggle("drawer-open", prefs.drawer);
    document.body.classList.toggle("params-open", prefs.params);
    document.body.classList.toggle("chrome-hidden", !prefs.chrome);
    document.body.dataset.chrome = isLight(prefs.theme.background)
      ? "light"
      : "dark";
    $("display").setAttribute("aria-expanded", String(prefs.drawer));
    $("settings").setAttribute("aria-expanded", String(prefs.params));
  }

  /**
   * Open one of the two panels, or shut it.
   *
   * Never both: they are drawn in the same place, and two sheets of glass
   * on top of each other is a bug that looks like a rendering fault.
   */
  function showPanel(which: "drawer" | "params", open: boolean) {
    prefs.drawer = which === "drawer" && open;
    prefs.params = which === "params" && open;
    applyChrome();
    savePrefs(prefs);
  }

  function showHelp(open: boolean) {
    document.body.classList.toggle("help-open", open);
  }

  /** The help card, written out of the same table the keys are read from. */
  function drawHelp() {
    const groups = [...new Set(helpRows().map((r) => r.group))];
    $("help-card").innerHTML =
      // Which gecko this is. The card is where anybody looks for it, and
      // the number comes from the kernel rather than from a string here,
      // so it cannot disagree with the release it was built from.
      `<h1 id="help-who">gecko-rs <span>${kernel.version()}</span></h1>` +
      `<div id="help-groups">` +
      groups
        .map(
          (group) =>
            `<section><h2>${group}</h2><dl>` +
            helpRows()
              .filter((r) => r.group === group)
              .map(
                (r) =>
                  `<dt>${r.keys.map((k) => `<kbd>${k}</kbd>`).join("")}</dt>` +
                  `<dd>${r.does}</dd>`,
              )
              .join("") +
            `</dl></section>`,
        )
        .join("") +
      // In the columns with the key groups rather than under them: the
      // browser balances what it is given, and the legend is one more
      // thing to balance.
      legend() +
      `</div>` +
      `<p id="help-hint">Click a node, edge or face to pick it;` +
      ` <kbd>W</kbd> and drag to catch a band;` +
      ` <kbd>M</kbd> aims at the geometry. Any key closes this.</p>`;
  }

  /**
   * What the classification colors mean.
   *
   * Read off the theme rather than written out, so the card cannot come
   * to disagree with the screen — the same reason the keys above it are
   * generated from the table they are matched against.
   */
  function legend() {
    const swatch = (color: string, says: string) =>
      `<span class="key"><i style="background:${color}"></i>${says}</span>`;
    return (
      `<section><h2>What a cell is classified on</h2>` +
      `<div id="help-legend">` +
      swatch(prefs.theme.onCorner, "on a corner") +
      swatch(prefs.theme.onCurve, "on a curve") +
      swatch(prefs.theme.onSurface, "on a surface") +
      swatch(prefs.theme.nodes, "on nothing") +
      `</div>` +
      `<p class="aside" data-test="legend-note">Nodes, edges and faces start` +
      ` here; the <b>class</b> box in the display panel turns it off. A` +
      ` <b>frozen</b> node is a cube, in whatever color the coloring` +
      ` gives it.</p></section>`
    );
  }
  drawHelp();

  async function screenshot() {
    say("saving…");
    try {
      const picture = await capture(engine, viewer.camera, prefs.shot);
      save(picture, shotName(new Date()), document);
      say("picture saved");
    } catch (e) {
      say(`could not save a picture: ${e}`);
    }
  }

  // --- one definition of what each action does -----------------------------
  //
  // The toolbar and the keyboard both come through here, so a button and its
  // shortcut cannot drift apart: there is only one of each action.
  const ACTIONS: Record<Action, () => void | Promise<void>> = {
    cube: createCube,
    undo: undoLast,
    open: openGeometry,
    picking: () => setPicking(viewer.aimedAtGeometry ? "blocks" : "geometry"),
    box: () => boxGeometry(),
    classify: classifyOrMerge,
    attach,
    mesh,
    export: exportMesh,
    finer: () => resegment(1),
    coarser: () => resegment(-1),
    freeze: freezeNode,
    merge: mergePicked,
    "merge-smooth": mergeSmooth,
    unclassify,
    glue: glueSelection,
    remove: removeSelection,
    slot: slotSheet,
    pillow: pillowSelection,
    smooth,
    "smooth-mesh": smoothMesh,
    "face-on-surface": faceOnSurface,
    "frame-field": frameFieldBlocking,
    "cross-field": toggleCrossField,
    "remove-chord": removeChord,
    "collapse-chord": collapseChord,
    "pillow-chord": pillowChord,
    // One "never mind", and the layer is the outer of the two things to
    // let go of: inside one, this is the way out, and outside one it is
    // the selection that goes.
    clear: () =>
      smoothingMesh
        ? stopSmoothingMesh()
        : layer
          ? leaveLayer()
          : clearSelection(),
    layer: enterLayer,
    "layer-on": () => stepLayer(1),
    "layer-back": () => stepLayer(-1),
    unpick,
    recenter,
    screenshot,
    "axis-x": () => lookDown("+x"),
    "axis-y": () => lookDown("+y"),
    "axis-z": () => lookDown("+z"),
    "axis--x": () => lookDown("-x"),
    "axis--y": () => lookDown("-y"),
    "axis--z": () => lookDown("-z"),
    faces: () => toggleLayer("faces"),
    blocks: () => toggleLayer("blocks"),
    edges: () => {
      prefs.edges.visible = !prefs.edges.visible;
      redraw();
      drawLayers();
      say(`edges ${prefs.edges.visible ? "shown" : "hidden"}`);
    },
    corners: () => toggleGeomLayer("corners"),
    curves: () => toggleGeomLayer("curves"),
    surfaces: () => toggleGeomLayer("surfaces"),
    internal: () => {
      prefs.faces.internal = !prefs.faces.internal;
      redraw();
      drawLayers();
      say(`internal faces ${prefs.faces.internal ? "shown" : "hidden"}`);
    },
    "lay-face": layFace,
    ribbon: layRibbon,
    quad: () => {
      prefs.quad = !prefs.quad;
      showQuad();
      savePrefs(prefs);
      // The shading is one camera's, so four views do without it. Said,
      // because a setting that stops working without a word is a fault
      // report waiting to be written.
      const shading = prefs.ao
        ? prefs.quad
          ? ", hollows plain here"
          : ", hollows shaded"
        : "";
      say((prefs.quad ? "split into four views" : "one view") + shading);
    },
    triad: () => {
      prefs.axes = !prefs.axes;
      viewer.axes.setVisible(prefs.axes);
      $<HTMLInputElement>("show-axes").checked = prefs.axes;
      savePrefs(prefs);
    },
    theme: () =>
      setTheme(isLight(prefs.theme.background) ? PRESETS.dark : PRESETS.light),
    drawer: () => showPanel("drawer", !prefs.drawer),
    console: () =>
      void showConsole(!document.body.classList.contains("console-open")),
    params: () => showPanel("params", !prefs.params),
    chrome: () => {
      prefs.chrome = !prefs.chrome;
      applyChrome();
      savePrefs(prefs);
    },
    help: () => showHelp(!document.body.classList.contains("help-open")),
  };

  function run(action: Action) {
    void ACTIONS[action]();
  }

  function lookDown(axis: Axis) {
    viewer.axes.lookDown(axis);
    say(`looking down ${axis}`);
  }

  function toggleLayer(group: Group) {
    prefs[group].visible = !prefs[group].visible;
    redraw();
    drawLayers();
    say(`${group} ${prefs[group].visible ? "shown" : "hidden"}`);
  }

  function toggleGeomLayer(group: GeomGroup) {
    prefs[group].visible = !prefs[group].visible;
    redraw();
    drawGeometryLayers();
    say(`geometric ${group} ${prefs[group].visible ? "shown" : "hidden"}`);
  }

  for (const [id, action] of [
    ["cube", "cube"],
    ["open", "open"],
    ["picking", "picking"],
    ["box", "box"],
    ["merge-smooth", "merge-smooth"],
    ["attach", "attach"],
    ["mesh", "mesh"],
    ["glue", "glue"],
    ["remove", "remove"],
    ["pillow", "pillow"],
    ["undo", "undo"],
    ["quad", "quad"],
    ["recenter", "recenter"],
    ["shot", "screenshot"],
    ["display", "drawer"],
    ["settings", "params"],
    ["console-open", "console"],
    ["help-open", "help"],
  ] as [string, Action][]) {
    $(id).addEventListener("click", () => run(action));
  } // The button says what it does, and does only that: the merge `K` makes
  // of a geometry selection is the key's, not the button's.
  $("classify").addEventListener("click", () => void classify());

  // --- the console's own keys ---------------------------------------------
  //
  // Enter runs, shift-enter makes a line, and the arrows walk what you have
  // typed — the three things every console does and that are noticed only
  // when one of them is missing.
  $("console-in").addEventListener("keydown", (e) => {
    const event = e as KeyboardEvent;
    const field = $<HTMLTextAreaElement>("console-in");
    if (event.key === "Tab" && !event.shiftKey) {
      event.preventDefault();
      complete(field);
      return;
    }
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      const source = field.value;
      field.value = "";
      field.rows = 1;
      choices = [];
      showHint();
      void runLua(source);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      void showConsole(false);
      return;
    }
    if (
      (event.key === "ArrowUp" || event.key === "ArrowDown") &&
      typed.length
    ) {
      // Only when the line is a single one: inside a block, the arrows are
      // how you move about in it.
      if (field.value.includes("\n")) return;
      event.preventDefault();
      walking = Math.min(
        typed.length,
        Math.max(0, walking + (event.key === "ArrowUp" ? -1 : 1)),
      );
      field.value = typed[walking] ?? "";
      return;
    }
    // Grow with what is in it, up to the cap the stylesheet sets.
    requestAnimationFrame(() => {
      field.rows = Math.min(8, field.value.split("\n").length);
    });
  });
  // The hint follows the cursor: typing, and moving about the line.
  $("console-in").addEventListener("input", () => {
    choices = [];
    showHint();
  });
  for (const kind of ["keyup", "click"]) {
    $("console-in").addEventListener(kind, (e) => {
      if (kind === "keyup" && (e as KeyboardEvent).key === "Tab") return;
      showHint();
    });
  }
  $("console-clear").addEventListener("click", () => {
    $("console-out").replaceChildren();
    $("console-in").focus();
  });
  $("console-save").addEventListener("click", () => {
    const script = kernel.script();
    saveBlob(
      new Blob([script], { type: "text/plain" }),
      fileName(new Date(), "lua"),
      document,
    );
    say("the session written out as a script");
  });

  $("console-save-blocking").addEventListener("click", () => {
    saveBlob(
      new Blob([kernel.blockingFile()], { type: "application/json" }),
      fileName(new Date(), "gblock"),
      document,
    );
    say("the blocking written out, without its classification");
  });

  // Any key closes the help card, which is why it is checked before the
  // table: a card you have to find the right key to dismiss is a trap.
  window.addEventListener("keydown", (e) => {
    if (document.body.classList.contains("help-open")) {
      e.preventDefault();
      showHelp(false);
      return;
    }
    // Tab inside the drawer is Tab: once it is open it has fields of its own
    // to walk through, and taking that away would make it unreachable by
    // keyboard.
    if (e.key === "Tab" && $("drawer").contains(document.activeElement)) return;
    const action = actionFor({
      key: e.key,
      code: e.code,
      shiftKey: e.shiftKey,
      ctrlKey: e.ctrlKey,
      metaKey: e.metaKey,
      altKey: e.altKey,
      target: e.target as unknown as {
        tagName?: string;
        isContentEditable?: boolean;
      },
    });
    if (!action) return;
    e.preventDefault();
    run(action);
  });
  $("help").addEventListener("click", () => showHelp(false));

  // Dropping a node is one command, sent once. The scene has been following
  // the mouse on its own copy; this is where the kernel takes it back over,
  // and the refresh below redraws from what the kernel actually holds.
  viewer.onDrop(async (name, to, carrying) => {
    // With the reach the settings panel asks for: a node dropped near an
    // entity is taken by it, and a reach of nothing means it is not.
    const reply = await send({
      op: "move_node",
      node: name,
      to,
      // Whatever else was picked comes along by the same offset — one
      // command, so one step of undo for one gesture.
      carrying,
      snap: prefs.box.snap,
    });
    message = reply.message;
    // A move makes and unmakes nothing, so the nodes are the only thing that
    // can have changed. If the kernel disagrees — a snap that consumed a
    // node, an origin that shifted — the whole view comes back instead.
    if (!(await refreshNodes())) await refresh();
  });
  window.addEventListener("resize", () => {
    engine.resize();
    viewer.resize();
  });

  applyChrome();
  // The kernel starts with its own default; this is the one in the drawer,
  // which is the one the person using it last chose.
  await setHistory();
  sayAim();
  engine.runRenderLoop(() => viewer.render());
  // Straight there: there is nothing on screen yet to glide away from.
  await refresh("jump");

  // --- test surface -----------------------------------------------------
  // State, not pixels: everything an end-to-end test needs, with no reliance
  // on GPU output or on the DOM's current shape.
  (window as unknown as Record<string, unknown>).__gecko = {
    stats: () => kernel.stats(),
    version: () => kernel.version(),
    message: () => message,
    revision: () => revision,
    counts: () => ({ nodes: viewer.nodeCount, edges: viewer.edgeCount }),
    names: () => viewer.names(),
    // The answer the click acts on and the halo is drawn from, and how
    // much of a ring reached the screen. Two numbers rather than a
    // screenshot: what matters is that the halo is around the cell a click
    // would take, and that is state.
    hovered: () => viewer.targeted,
    halo: () => viewer.haloDrawn,
    haloBox: () => viewer.haloBox,
    target: (x: number, y: number) => viewer.targetAt(x, y),
    theme: () => ({ ...prefs.theme }),
    setTheme: (t: Theme) => setTheme(t),
    display: () => viewer.display,
    prefs: () => structuredClone(prefs),
    run: (action: Action) => run(action),
    capture: (options: { scale: number; transparent: boolean }) =>
      capture(engine, viewer.camera, options),
    chrome: () => ({
      drawer: document.body.classList.contains("drawer-open"),
      params: document.body.classList.contains("params-open"),
      hidden: document.body.classList.contains("chrome-hidden"),
      help: document.body.classList.contains("help-open"),
      tone: document.body.dataset.chrome,
    }),
    surface: (group: Group) => {
      const s = viewer.surface(group);
      // Typed arrays do not survive the bridge out of the page; a test wants
      // the numbers, not the buffers.
      return (
        s && {
          ...s,
          positions: Array.from(s.positions),
          faces: Array.from(s.faces),
          blocks: Array.from(s.blocks),
        }
      );
    },
    axesVisible: () => viewer.axes.visible,
    split: () => viewer.split,
    pane: () => viewer.aimedAtPane,
    paneCamera: () => viewer.paneCamera(),
    dragPlane: () => viewer.dragPlane(),
    grownBy: () => viewer.grownBy,
    picking: () => (viewer.aimedAtGeometry ? "geometry" : "blocks"),
    surfaceSelection: () => viewer.surfaceSelection,
    geomSelection: () => viewer.geomSelection,
    selectGeom: (spots: Spot[]) => viewer.selectGeom(spots),
    toggleEntity: (spot: Spot) => toggleEntity(spot),
    pickGeometry: (x: number, y: number) => viewer.pickGeometry(x, y),
    geomCount: (group: GeomGroup) => viewer.geomCount(group),
    skinCount: () => viewer.skinCount,
    geomTags: (group: GeomGroup) => viewer.geomTags(group),
    geomLook: (group: GeomGroup, tag: number) => viewer.geomLook(group, tag),
    /** Load a geometry without a file picker, which a test cannot drive
     *  from inside the page. The path through the kernel is the same one. */
    loadGeometry: (name: string, text: string) => loadGeometry(name, text),
    /** Jump the camera onto an axis without the animation, so a test asserts
     *  where it landed rather than racing it. */
    snapTo: (axis: Axis) => viewer.axes.snapTo(axis),
    pickAxis: (x: number, y: number) => viewer.axes.pick(x, y),
    axisScreen: (axis: Axis) => viewer.axes.axisScreen(axis),
    frameTime: () => engine.getDeltaTime(),
    camera: () => ({
      alpha: viewer.camera.alpha,
      beta: viewer.camera.beta,
      radius: viewer.camera.radius,
      closest: viewer.camera.lowerRadiusLimit,
      far: viewer.camera.maxZ,
      // In model coordinates, like `nodePosition`.
      target: viewer.camera.target
        .asArray()
        .map((x, i) => x + viewer.center[i]),
    }),
    pickNode: (x: number, y: number) => viewer.pickNode(x, y),
    pickHandle: (x: number, y: number) => viewer.pickHandle(x, y),
    /** What is drawn while a quadrangle is being laid: how big a mark for a
     *  corner comes out in pixels, and how many provisional sides run to
     *  the pointer. */
    layingAcross: () => viewer.layingAcross(),
    aimedSides: () => viewer.aimedSides,
    pickSurface: (x: number, y: number) => viewer.pickSurface(x, y),
    faceScreen: (name: number) => viewer.faceScreen(name),
    blockScreen: (name: number) => viewer.blockScreen(name),
    edgeScreen: (name: number) => viewer.edgeScreen(name),
    edgeLine: (name: number) => viewer.edgeLine(name),
    netsDrawn: () => ({ ...viewer.netsDrawn }),
    controlHandles: () => viewer.controlHandles,
    sectionWidget: () => viewer.sectionWidget,
    sectionPlane: () => viewer.sectionPlane,
    faceDrawn: (name: number) => viewer.faceDrawn(name),
    faceOutline: (name: number) => viewer.faceOutline(name),
    /** Where a point of the model is on screen, in CSS pixels. */
    screenOf: (p: [number, number, number]) => viewer.screenOf(p),
    /** Ask the kernel a question as Lua does, for a test to read the
     *  model by. */
    query: (kind: string, arg = "") =>
      JSON.parse(kernel.direct.query(kind, arg)),
    selection: () => viewer.selection,
    selectedBlocks: () => viewer.selectedBlocks,
    chooseBlock: (block: number) => chooseBlock(block),
    selectedNodes: () => viewer.selectedNodes,
    selectNodes: (names: number[]) => viewer.selectNodes(names),
    /** What a selection made from outside the pointer would have done to
     *  the toolbar. The gestures call it themselves. */
    showVerbs: () => showVerbs(),
    nodeState: (name: number) => viewer.nodeState(name),
    /** The rebasing origin each thing on screen was drawn against;
     *  they have to agree or the scene is in pieces. */
    origins: () => viewer.origins(),
    /** What is actually on screen for a node: the shape of its handle
     *  and the color that handle is wearing. */
    nodesDrawn: () => viewer.nodesDrawn,
    groupsShown: () => viewer.groupsShown,
    nodeShape: (name: number) => viewer.nodeShape(name),
    /** How big the drawing settings actually made things. */
    handleAcross: (name: number) => viewer.handleAcross(name),
    edgeRibbonWidth: () => viewer.edgeRibbonWidth,
    nodeTint: (name: number) => viewer.nodeTint(name),
    sheet: () => viewer.highlighted,
    litDrawn: () => viewer.litDrawn,
    occluding: () => viewer.occluding,
    shadedNames: () => viewer.shadedNames,
    selectedEdge: () => viewer.selectedEdge,
    pickEdge: (x: number, y: number) => viewer.pickEdge(x, y),
    pickEdgeByName: (edge: number) => chooseEdge(edge),
    /** Pick a node the way a click on it does — through the same
     *  function, so the order of the clicks is recorded too. */
    pickNodeByName: (name: number) => pickNode(name),
    aimedAt: () => viewer.aimedAt,
    aimLines: () => viewer.aimLines,
    edgeEndsOnScreen: (edge: number) => viewer.edgeEndsOnScreen(edge),
    edgeNames: () => viewer.edgeNames(),
    edgeMidpoint: (edge: number) => viewer.edgeMidpoint(edge),
    /** How many meshes and line systems the sheets and chords shown are
     *  drawn with, for a test. */
    overlaysDrawn: () => viewer.overlaysDrawn,
    choose: (pick: Pick | null) => choose(pick),
    nodeScreen: (name: number) => viewer.nodeScreen(name),
    /** The kernel's quality figures under a metric, and how many of the
     *  cells picked are drawn. */
    quality: (metric?: Metric, cells?: Cells) => kernel.quality(metric, cells),
    badCellsDrawn: () => viewer.badCount,
    skinScores: () => Array.from(viewer.skinScores ?? []),
    missedDrawn: () => viewer.missedCount,
    nodePosition: (name: number) => viewer.nodePosition(name),
    center: () => viewer.center,
    apply: (command: Record<string, unknown>) => kernel.apply(command),
    refresh: () => refresh(),
    recenter: () => viewer.frameAll(),
    /** Put the camera at a distance, without the wheel's thirty-five notches.
     *  What lets a test say "and from twice as far away it looks the same". */
    setRadius: (radius: number) => {
      viewer.camera.radius = radius;
    },
    /** Stop the camera drifting. Babylon keeps applying inertia for a while
     *  after a gesture, so a test that wants to show nothing *else* moved the
     *  camera has to be able to say that nothing was still moving it. */
    stopCamera: () => {
      viewer.camera.inertialAlphaOffset = 0;
      viewer.camera.inertialBetaOffset = 0;
      viewer.camera.inertialRadiusOffset = 0;
      viewer.camera.inertialPanningX = 0;
      viewer.camera.inertialPanningY = 0;
    },
    /**
     * Resolves once the camera has stopped and the scene has drawn twice
     * more.
     *
     * Framing glides, so without the first half a test that aims a mouse
     * straight after one aims at where the model used to be — and is right
     * often enough to look like it works.
     */
    settled: () =>
      new Promise<void>((resolve) => {
        const tick = () => {
          if (viewer.cameraMoving) {
            requestAnimationFrame(tick);
            return;
          }
          requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
        };
        tick();
      }),
  };
  document.body.dataset.ready = "1";
}

boot().catch((e) => {
  document.body.dataset.error = String(e);
  const status = document.getElementById("status");
  if (status) status.textContent = String(e);
  console.error(e);
});
