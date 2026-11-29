/**
 * Turning the view's quadrangles into something a scene can hold.
 *
 * Pure arithmetic on typed arrays, with no Babylon in sight, because this is
 * where the two things worth testing live: which quadrangles get drawn, and
 * where shrinking puts their corners.
 *
 * **One surface, two meshes.** The kernel ships each quadrangle once, carrying
 * both the face's name and the block's. Drawing faces and drawing blocks is
 * then the same geometry read twice — differing in which name picks the
 * color, and which center the shrink pulls towards. That is why they can both
 * be on at once and still be two separate things on screen.
 *
 * Vertices are **not** shared between quadrangles. They cannot be: each one
 * has its own color and is pulled towards its own center, so a corner on
 * three faces is three different points.
 */

import type { MeshView, View } from "./decode";
import { ANCHOR, colorForId, FAMILY, hexToRgb } from "./palette";

/**
 * One color for everything, one per cell name, or one per **kind of thing
 * the cell is classified on**.
 *
 * The third is the one worth explaining. `class` says nothing about which
 * cell this is and everything about where it belongs: one color for a
 * cell on a corner of the model, one for a curve, one for a surface, and
 * the group's own color for a cell on nothing. Three colors and a legend
 * rather than a hue per entity — what you are reading off is whether the
 * blocking has taken hold of the geometry, and that is a question with
 * four answers.
 */
export type Coloring = "uniform" | "id" | "class" | "group" | "quality";

/**
 * The color a cell of quality `q` is drawn in — the worst scaled Jacobian of
 * its corners. Green at one, through yellow and orange, to red at nought,
 * and a darker red for a cell turned inside out, so that those are never
 * mistaken for the merely poor.
 */
export function qualityColor(q: number): [number, number, number] {
  if (q < 0) return [0.62, 0.05, 0.08];
  const stops: [number, [number, number, number]][] = [
    [0, [0.92, 0.18, 0.14]],
    [0.2, [0.97, 0.5, 0.13]],
    [0.5, [0.96, 0.84, 0.26]],
    [1, [0.27, 0.72, 0.36]],
  ];
  for (let i = 1; i < stops.length; i++) {
    const [b, cb] = stops[i];
    if (q <= b) {
      const [a, ca] = stops[i - 1];
      const t = (q - a) / (b - a);
      return [0, 1, 2].map((k) => ca[k] + (cb[k] - ca[k]) * t) as [
        number,
        number,
        number,
      ];
    }
  }
  return stops[stops.length - 1][1];
}

export interface SurfaceOptions {
  /** Which name picks the color, and which center the shrink pulls towards. */
  by: "face" | "block";
  coloring: Coloring;
  /** Used when `coloring` is `"uniform"`. */
  uniform: string;
  /** 1 leaves a cell where it is; smaller pulls it towards its own center. */
  shrink: number;
  /** Draw faces that have a block on both sides.
   *
   *  Only meaningful for `by: "face"`. A block is a closed shell, so it keeps
   *  all six of its own whatever this says — otherwise shrinking one would
   *  open it. */
  internal: boolean;
  /** Faces to paint in a color of their own, whatever the coloring says:
   *  what the user has picked. Keyed by face name, so a selected face stands
   *  out on both meshes at once. */
  highlight?: ReadonlyMap<number, string>;
  /** Blocks to paint in the color of a pick, every face of them: what the
   *  user has picked when it is blocks. */
  highlightBlocks?: ReadonlySet<number>;
  /** The color a face wears for what it is classified on, keyed by face
   *  name, and only when `coloring` is `class`. Beaten by `highlight`:
   *  what you have picked is more urgent than where it belongs. Only
   *  meaningful for `by: "face"` — a block is classified on nothing. */
  classified?: ReadonlyMap<number, string>;
  /** Which quadrangles to draw at all, by their index in the view. Left
   *  out, every one of them is drawn; given, it is how a filter on the
   *  groups keeps the rest of the model off the screen. */
  only?: ReadonlySet<number>;
  /** The curved faces of a blocking of a higher degree, by face name: each
   *  drawn as a grid of the points of its patch rather than as the flat
   *  quadrangle of its corners. A face with no patch here is drawn flat. */
  patches?: ReadonlyMap<number, FacePatch>;
}

/**
 * The points of a face's patch, `samples` along each of its two directions
 * — `u` the outer one — relative to the view's center, three numbers a
 * point; and which of the face's nodes are at the patch's corners, in the
 * order `(0, 0)`, `(1, 0)`, `(1, 1)`, `(0, 1)`.
 */
export interface FacePatch {
  corners: readonly number[];
  samples: number;
  points: Float32Array;
}

/** Where each corner of a patch is in its parameters, in corner order. */
const PATCH_CORNER: readonly [number, number][] = [
  [0, 0],
  [1, 0],
  [1, 1],
  [0, 1],
];

/**
 * How one drawn quadrangle reads its face's patch: the parameters of its
 * first corner, and how they change towards its second and its fourth —
 * a quarter turn or a mirror of the patch's own, so that every point of
 * the grid is one of the patch's samples. Nothing when the quadrangle's
 * corners are not the patch's: a patch from another view than this one.
 */
function patchFrame(
  view: View,
  q: number,
  patch: FacePatch,
): {
  origin: [number, number];
  s: [number, number];
  t: [number, number];
} | null {
  const at: [number, number][] = [];
  for (let k = 0; k < 4; k++) {
    const corner = patch.corners.indexOf(view.names[view.quads[q * 4 + k]]);
    if (corner < 0) return null;
    at.push(PATCH_CORNER[corner]);
  }
  const towards = (k: number): [number, number] => [
    at[k][0] - at[0][0],
    at[k][1] - at[0][1],
  ];
  return { origin: at[0], s: towards(1), t: towards(3) };
}

export interface SurfaceData {
  /** Three per vertex, four vertices per quadrangle. */
  positions: Float32Array;
  /** Six per quadrangle: two triangles. */
  indices: Uint32Array;
  /** Four per vertex, RGBA. The alpha is left at 1 — a group's transparency
   *  is one number on its material, not a thousand copies in a buffer. */
  colors: Float32Array;
  /** The face each drawn quadrangle belongs to.
   *
   *  Carried whichever group this is, because picking has to answer "which
   *  face" even when what is on screen is the blocks. */
  faces: Uint32Array;
  /** The block each drawn quadrangle belongs to. */
  blocks: Uint32Array;
  /** Three per vertex, pointing **out of the block** the quadrangle
   *  bounds.
   *
   *  Worked out here rather than left to the renderer, because here is the
   *  only place that knows which way is out. The winding alone does not:
   *  it is the kernel's, it points into the block, and a reader who only
   *  has the drawn quadrangles cannot tell — a block contributes as few as
   *  one face to what is drawn, its neighbours having claimed the rest,
   *  and a single flat quadrangle says nothing about which side of it is
   *  solid. The block's own center does say, and `centers` has it from
   *  all six faces whether they are drawn or not. */
  normals: Float32Array;
}

const EMPTY: SurfaceData = {
  positions: new Float32Array(0),
  indices: new Uint32Array(0),
  colors: new Float32Array(0),
  faces: new Uint32Array(0),
  blocks: new Uint32Array(0),
  normals: new Float32Array(0),
};

/**
 * Which quadrangles to draw.
 *
 * For blocks, all of them. For faces, one per face name — a face shared by two
 * blocks arrives twice, once per block, and it is still one face — and then
 * only the shared ones or only the unshared ones, as asked.
 */
/**
 * The color of a cell by the groups it is in: the **lowest** group it
 * belongs to, since a cell can be in several and a pixel can only be one
 * color. A cell in no group at all gets none, and falls back to whatever
 * its group's own color is.
 *
 * The mask arrives in two halves because the browser has no `u64` worth
 * using; `lo` is bits 0 to 31 and `hi` the rest.
 */
export function groupColor(lo: number, hi: number): string | undefined {
  if (lo === 0 && hi === 0) return undefined;
  // `Math.log2` of the lowest set bit, which for a power of two is exact.
  const bit = lo !== 0 ? Math.log2(lo & -lo) : 32 + Math.log2(hi & -hi);
  return colorForId(bit, FAMILY.groups);
}

export function quadsToDraw(
  view: View,
  by: "face" | "block",
  internal: boolean,
  only?: ReadonlySet<number>,
): number[] {
  const count = view.quadFaces.length;
  const wanted = (q: number) => only === undefined || only.has(q);
  if (by === "block") {
    return Array.from({ length: count }, (_, q) => q).filter(wanted);
  }

  const sides = new Map<number, number>();
  for (const name of view.quadFaces)
    sides.set(name, (sides.get(name) ?? 0) + 1);

  const kept: number[] = [];
  const taken = new Set<number>();
  for (let q = 0; q < count; q++) {
    const name = view.quadFaces[q];
    if (taken.has(name)) continue;
    if (!wanted(q)) continue;
    if (!internal && (sides.get(name) ?? 0) > 1) continue;
    taken.add(name);
    kept.push(q);
  }
  return kept;
}

/** The center each quadrangle shrinks towards. */
function centers(
  view: View,
  by: "face" | "block",
): Map<number, [number, number, number]> {
  const names = by === "face" ? view.quadFaces : view.quadBlocks;
  const sums = new Map<number, [number, number, number, number]>();
  for (let q = 0; q < names.length; q++) {
    const at = sums.get(names[q]) ?? [0, 0, 0, 0];
    for (let k = 0; k < 4; k++) {
      const p = view.quads[q * 4 + k] * 3;
      at[0] += view.positions[p];
      at[1] += view.positions[p + 1];
      at[2] += view.positions[p + 2];
      at[3] += 1;
    }
    sums.set(names[q], at);
  }
  // A plain mean over the corners as they are listed. For a block it counts
  // each of the eight corners three times — once per face it is on — which,
  // being the same count for every corner, lands on the same point as
  // averaging them once. For anything less regular it is an area-weighted
  // center, which is still exactly what a shrink wants.
  const out = new Map<number, [number, number, number]>();
  for (const [name, [x, y, z, n]] of sums) out.set(name, [x / n, y / n, z / n]);
  return out;
}

/**
 * One `SurfaceData` per block.
 *
 * Not one for the lot. Babylon sorts transparent **meshes** back to front
 * and does nothing about the triangles inside one, so a single mesh holding
 * every cell leaves it nothing to sort: a block behind another could be
 * drawn over it. A mesh per block gives the sorter something to work with,
 * at the cost of a draw call each — which is the trade to revisit when
 * there are thousands of them, not now.
 */
/**
 * The two sets of centers every quadrangle is placed against: the one its
 * group shrinks towards, and the block's own, which says which side of it is
 * solid.
 *
 * Worked out **once for the model**. They used to be worked out inside the
 * per-block build, which meant a walk of every quadrangle in the model for
 * each block in it: at two hundred blocks that was already most of a redraw,
 * and it grew as the square. Measured at 0.71 ms a block over ninety blocks
 * and 1.28 over two hundred — the bend in that curve is this call.
 */
interface Middles {
  middle: Map<number, [number, number, number]>;
  solid: Map<number, [number, number, number]>;
}

function middlesOf(view: View, by: "face" | "block"): Middles {
  const middle = centers(view, by);
  // The block's own center, whichever group this is: the shrink pulls a
  // face towards the face's middle, and a face's middle is **in** the
  // face — no use at all for telling which side of it is solid.
  const solid = by === "block" ? middle : centers(view, "block");
  return { middle, solid };
}

export function buildSurfaces(
  view: View,
  options: SurfaceOptions,
): { block: number; data: SurfaceData }[] {
  const kept = quadsToDraw(view, options.by, options.internal, options.only);
  const byBlock = new Map<number, number[]>();
  for (const q of kept) {
    const block = view.quadBlocks[q];
    const already = byBlock.get(block);
    if (already) already.push(q);
    else byBlock.set(block, [q]);
  }
  const middles = middlesOf(view, options.by);
  return [...byBlock.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([block, quads]) => ({
      block,
      data: buildFrom(view, options, quads, middles),
    }));
}

/**
 * The same, for a few blocks only.
 *
 * What a drag redraws: the node that moved is a corner of at most a handful
 * of blocks, and the rest of the model is where it was. The centers and the
 * list of quadrangles to draw are still worked out for the whole model —
 * both are a single pass and neither allocates per block — but the buffers,
 * which are the expensive part, are built for the blocks that asked.
 */
export function buildSurfacesOf(
  view: View,
  options: SurfaceOptions,
  which: Set<number>,
): Map<number, SurfaceData> {
  const out = new Map<number, SurfaceData>();
  if (!which.size) return out;
  const byBlock = new Map<number, number[]>();
  for (const q of quadsToDraw(
    view,
    options.by,
    options.internal,
    options.only,
  )) {
    const block = view.quadBlocks[q];
    if (!which.has(block)) continue;
    const already = byBlock.get(block);
    if (already) already.push(q);
    else byBlock.set(block, [q]);
  }
  const middles = middlesOf(view, options.by);
  for (const [block, quads] of byBlock) {
    out.set(block, buildFrom(view, options, quads, middles));
  }
  return out;
}

export function buildSurface(view: View, options: SurfaceOptions): SurfaceData {
  return buildFrom(
    view,
    options,
    quadsToDraw(view, options.by, options.internal, options.only),
    middlesOf(view, options.by),
  );
}

function buildFrom(
  view: View,
  options: SurfaceOptions,
  kept: number[],
  { middle, solid }: Middles,
): SurfaceData {
  if (!kept.length) return EMPTY;

  const names = options.by === "face" ? view.quadFaces : view.quadBlocks;
  const dimension = options.by === "face" ? FAMILY.faces : FAMILY.blocks;
  const uniform = hexToRgb(options.uniform);

  // Each kept quadrangle is one drawn quadrangle when it is flat, and a
  // grid of them when its face is curved: worked out first, so that the
  // buffers are allocated once.
  const plans = kept.map((q) => {
    const patch = options.patches?.get(view.quadFaces[q]);
    const frame = patch && patchFrame(view, q, patch);
    return patch && frame ? { patch, frame } : null;
  });
  const drawn = plans.reduce(
    (n, plan) => n + (plan ? (plan.patch.samples - 1) ** 2 : 1),
    0,
  );

  const positions = new Float32Array(drawn * 12);
  const colors = new Float32Array(drawn * 16);
  const indices = new Uint32Array(drawn * 6);
  const faces = new Uint32Array(drawn);
  const blocks = new Uint32Array(drawn);
  const normals = new Float32Array(drawn * 12);

  let i = 0;
  kept.forEach((q, n) => {
    const name = names[q];
    const c = middle.get(name) ?? [0, 0, 0];
    const picked =
      options.highlight?.get(view.quadFaces[q]) ??
      (options.highlightBlocks?.has(view.quadBlocks[q]) ? ANCHOR : undefined);
    const classified =
      options.coloring === "class" && options.by === "face"
        ? options.classified?.get(view.quadFaces[q])
        : undefined;
    const grouped =
      options.coloring === "group"
        ? groupColor(view.quadGroupsLo[q], view.quadGroupsHi[q])
        : undefined;
    const rgb = picked
      ? hexToRgb(picked)
      : classified
        ? hexToRgb(classified)
        : grouped
          ? hexToRgb(grouped)
          : options.coloring === "id"
            ? hexToRgb(colorForId(name, dimension))
            : uniform;

    // One drawn quadrangle with these four corners, in the kernel's
    // winding: its vertices, colors, two triangles and normal.
    const emit = (corner: (k: number, axis: number) => number) => {
      faces[i] = view.quadFaces[q];
      blocks[i] = view.quadBlocks[q];
      for (let k = 0; k < 4; k++) {
        const v = (i * 4 + k) * 3;
        for (let axis = 0; axis < 3; axis++) {
          positions[v + axis] =
            c[axis] + (corner(k, axis) - c[axis]) * options.shrink;
        }
        const col = (i * 4 + k) * 4;
        colors[col] = rgb[0];
        colors[col + 1] = rgb[1];
        colors[col + 2] = rgb[2];
        colors[col + 3] = 1;
      }

      // Two triangles, keeping the quadrangle's outward winding.
      const base = i * 4;
      indices.set([base, base + 1, base + 2, base, base + 2, base + 3], i * 6);

      // And the normal, turned to face out of the block.
      //
      // One per quadrangle rather than one per corner averaged over the
      // faces that meet there: a block is a box with creases, and a corner
      // shared by three faces has three normals, not one. The vertices are
      // not shared here, which is what makes that possible.
      const at = i * 12;
      const normal = facing(positions, at, solid.get(view.quadBlocks[q]));
      for (let k = 0; k < 4; k++) {
        normals[at + k * 3] = normal[0];
        normals[at + k * 3 + 1] = normal[1];
        normals[at + k * 3 + 2] = normal[2];
      }
      i++;
    };

    const plan = plans[n];
    if (!plan) {
      emit((k, axis) => view.positions[view.quads[q * 4 + k] * 3 + axis]);
      return;
    }
    // The grid of a curved face, in the quadrangle's own directions —
    // first corner to second, first to fourth — read off the patch's
    // samples through the turn between the two.
    const { patch, frame } = plan;
    const m = patch.samples - 1;
    const sample = (a: number, b: number) => {
      const u = Math.round(
        frame.origin[0] * m + frame.s[0] * a + frame.t[0] * b,
      );
      const v = Math.round(
        frame.origin[1] * m + frame.s[1] * a + frame.t[1] * b,
      );
      return (u * patch.samples + v) * 3;
    };
    for (let a = 0; a < m; a++) {
      for (let b = 0; b < m; b++) {
        const ends = [
          sample(a, b),
          sample(a + 1, b),
          sample(a + 1, b + 1),
          sample(a, b + 1),
        ];
        emit((k, axis) => patch.points[ends[k] + axis]);
      }
    }
  });

  return { positions, indices, colors, faces, blocks, normals };
}

/**
 * One quadrangle's normal, pointing away from `inside`.
 *
 * The cross product of its first two edges gives the plane; which of the
 * two ways along it is the outside is the one question the quadrangle
 * cannot answer alone, and `inside` answers it. Without a point known to
 * be in the solid there is nothing to compare against: a flat quadrangle
 * is the same flat quadrangle from either side, and a block that
 * contributes one face to the drawing is exactly that case.
 */
function facing(
  positions: Float32Array,
  at: number,
  inside: readonly [number, number, number] | undefined,
): [number, number, number] {
  const p = (k: number, axis: number) => positions[at + k * 3 + axis];
  const u = [p(1, 0) - p(0, 0), p(1, 1) - p(0, 1), p(1, 2) - p(0, 2)];
  const v = [p(3, 0) - p(0, 0), p(3, 1) - p(0, 1), p(3, 2) - p(0, 2)];
  let n: [number, number, number] = [
    u[1] * v[2] - u[2] * v[1],
    u[2] * v[0] - u[0] * v[2],
    u[0] * v[1] - u[1] * v[0],
  ];
  const length = Math.hypot(n[0], n[1], n[2]);
  // A quadrangle with no area has no normal. Zero rather than a guess:
  // nothing is drawn of it to shade.
  if (!length) return [0, 0, 0];
  n = [n[0] / length, n[1] / length, n[2] / length];
  if (!inside) return n;
  const away =
    (p(0, 0) - inside[0]) * n[0] +
    (p(0, 1) - inside[1]) * n[1] +
    (p(0, 2) - inside[2]) * n[2];
  return away < 0 ? [-n[0], -n[1], -n[2]] : n;
}

/**
 * The edges, each as the points it is drawn through — flat, three numbers a
 * point: its two ends when it is straight, and the points along its curve
 * when the blocking is of a higher degree — pulled towards the middle of
 * its chord by `shrink`.
 *
 * `curves` holds, by edge name, the points of every curved edge relative to
 * the view's center, from the first of its two ends to the second, as the
 * view lists them. An edge it has nothing for is straight.
 */
export function edgePolylines(
  view: View,
  shrink: number,
  curves?: Map<number, Float32Array> | null,
): number[][] {
  const out: number[][] = [];
  for (let e = 0; e < view.edges.length; e += 2) {
    const a = view.edges[e] * 3;
    const b = view.edges[e + 1] * 3;
    const mid = [0, 1, 2].map(
      (k) => (view.positions[a + k] + view.positions[b + k]) / 2,
    );
    const along = curves?.get(view.edgeNames[e / 2]);
    const points = along ?? [
      view.positions[a],
      view.positions[a + 1],
      view.positions[a + 2],
      view.positions[b],
      view.positions[b + 1],
      view.positions[b + 2],
    ];
    const line = new Array<number>(points.length);
    for (let i = 0; i < points.length; i++) {
      const m = mid[i % 3];
      line[i] = m + (points[i] - m) * shrink;
    }
    out.push(line);
  }
  return out;
}

/**
 * The edges, each pulled towards its own midpoint.
 *
 * Six numbers per segment. Shrinking these is what separates the wireframe
 * from the surfaces it used to sit exactly on top of — which is the point of
 * having the control at all.
 */
export function edgeSegments(view: View, shrink: number): Float32Array {
  const out = new Float32Array((view.edges.length / 2) * 6);
  for (let e = 0; e < view.edges.length; e += 2) {
    const a = view.edges[e] * 3;
    const b = view.edges[e + 1] * 3;
    const at = (e / 2) * 6;
    for (let axis = 0; axis < 3; axis++) {
      const mid = (view.positions[a + axis] + view.positions[b + axis]) / 2;
      out[at + axis] = mid + (view.positions[a + axis] - mid) * shrink;
      out[at + 3 + axis] = mid + (view.positions[b + axis] - mid) * shrink;
    }
  }
  return out;
}

/**
 * The mesh's skin, as a surface and as a wireframe.
 *
 * Its own builder rather than `buildSurface`'s: a mesh has no selection, no
 * shrink and no classification — it is the answer rather than the thing
 * being worked on — and it has a hundred times as many quadrangles, so the
 * arithmetic per quadrangle is worth keeping to what it needs.
 *
 * Colored by the **block** each quadrangle came out of, so a hexahedron
 * wears the color of the block it was cut from and the two pictures agree —
 * or by the **quality** of the hexahedron it is a face of.
 */
export function buildMesh(
  mesh: MeshView,
  options: { uniform: string; coloring: Coloring },
): SurfaceData {
  const n = mesh.blocks.length;
  if (!n) return EMPTY;
  const positions = new Float32Array(n * 12);
  const colors = new Float32Array(n * 16);
  const indices = new Uint32Array(n * 6);
  const normals = new Float32Array(n * 12);
  const uniform = hexToRgb(options.uniform);

  // The middle of the skin, to turn its normals outward against.
  //
  // The skin is a closed surface, so its own middle is inside it, and that
  // is all the question needs — there are no block centers to be had here,
  // the skin being the outside of the whole mesh rather than a box. A
  // deeply folded one could have a face whose middle is on the wrong side
  // of that point; nothing but the shading reads these, and the shading
  // would be a shade out on that face.
  const inside: [number, number, number] = [0, 0, 0];
  for (let i = 0; i < mesh.positions.length; i += 3) {
    inside[0] += mesh.positions[i];
    inside[1] += mesh.positions[i + 1];
    inside[2] += mesh.positions[i + 2];
  }
  const count = mesh.positions.length / 3 || 1;
  inside[0] /= count;
  inside[1] /= count;
  inside[2] /= count;

  for (let q = 0; q < n; q++) {
    const rgb =
      options.coloring === "id"
        ? hexToRgb(colorForId(mesh.blocks[q], FAMILY.blocks))
        : options.coloring === "quality"
          ? qualityColor(mesh.quality[q])
          : uniform;
    for (let k = 0; k < 4; k++) {
      const node = mesh.quads[q * 4 + k];
      for (let axis = 0; axis < 3; axis++) {
        positions[(q * 4 + k) * 3 + axis] = mesh.positions[node * 3 + axis];
      }
      colors.set([rgb[0], rgb[1], rgb[2], 1], (q * 4 + k) * 4);
    }
    const base = q * 4;
    indices.set([base, base + 1, base + 2, base, base + 2, base + 3], q * 6);
    const at = q * 12;
    const normal = facing(positions, at, inside);
    for (let k = 0; k < 4; k++) {
      normals[at + k * 3] = normal[0];
      normals[at + k * 3 + 1] = normal[1];
      normals[at + k * 3 + 2] = normal[2];
    }
  }
  return {
    positions,
    indices,
    colors,
    faces: new Uint32Array(n),
    blocks: mesh.blocks,
    normals,
  };
}

/**
 * Every edge of the skin, once.
 *
 * Deduplicated by the pair of nodes it joins: each quadrangle has four
 * sides and all but the ones round the rim are shared with a neighbor, so
 * drawing them per quadrangle would draw nearly every line twice.
 */
export function meshEdges(mesh: MeshView): Float32Array {
  const seen = new Set<number>();
  const out: number[] = [];
  const count = mesh.quads.length / 4;
  for (let q = 0; q < count; q++) {
    for (let k = 0; k < 4; k++) {
      const a = mesh.quads[q * 4 + k];
      const b = mesh.quads[q * 4 + ((k + 1) % 4)];
      // One number for the pair, smaller end first, so a side met from
      // either of its quadrangles is the same side.
      const key = a < b ? a * 4294967296 + b : b * 4294967296 + a;
      if (seen.has(key)) continue;
      seen.add(key);
      for (const node of [a, b]) {
        out.push(
          mesh.positions[node * 3],
          mesh.positions[node * 3 + 1],
          mesh.positions[node * 3 + 2],
        );
      }
    }
  }
  return new Float32Array(out);
}
