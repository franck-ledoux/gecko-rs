/**
 * What the application talks to: the session, in this very tab.
 *
 * **Synchronous**, because it is here. It was asynchronous for as long as
 * there was a second kernel at the end of a socket, and a promise per call
 * was the price of pretending the two were alike. There is one kernel now
 * — the page holds it, and Lua holds it, and the binary that serves the
 * page does not — so the pretence has gone with the socket.
 */

export interface Reply {
  ok: boolean;
  message: string;
  viewChanged: boolean;
  /** The line of Lua that would have made this command, for the console
   *  to echo. Absent for the commands that leave no line. */
  script?: string;
  /** A refused pillowing's way out: the faces of a pillow surface that
   *  would pass instead. Absent when there is none. */
  offer?: { face: number; block: number }[];
}

/**
 * What there is of a geometry, and **which** geometry.
 *
 * `generation` counts loads rather than describing one. A client holds the
 * number it last drew and re-fetches when it differs — which is right for a
 * load it did not make itself, such as one typed into the Python console,
 * and which two geometries of identical size would defeat if the counts were
 * what was compared.
 */
export interface GeometryStats {
  generation: number;
  /** Absent when nothing is loaded. */
  corners?: number;
  curves?: number;
  surfaces?: number;
  segments?: number;
  triangles?: number;
}

export interface Stats {
  nodes: number;
  edges: number;
  faces: number;
  blocks: number;
  /** Open sheets of faces, each one a connected component — a blocking of a
   *  surface, on its way to being blocks. Not counted among them. */
  patches: number;
  geometry: GeometryStats;
  /** How much of the blocking is pinned to the geometry. */
  classified: { nodes: number; edges: number; faces: number; frozen: number };
  /** How far back the session can go, and how far back it can go *now*.
   *  `back` is what decides whether the undo button is live. */
  history: { steps: number; back: number };
  /** The mesh, if one has been built since the last edit. `generation`
   *  counts builds **and** the edits that threw one away, so a client
   *  holding the picture learns when it has gone. */
  mesh: {
    generation: number;
    nodes?: number;
    hexes?: number;
    /** Quadrangles of the faces that bound no block. */
    quads?: number;
    /** A smoothing of the mesh under way: rounds finished, how many, and
     *  how far through the one under way, 0 to 1. */
    smoothing?: { round: number; rounds: number; through: number };
  };
  /** The sheets and chords shown: how many, and a number that changes
   *  whenever what they look like does. */
  overlays: { generation: number; count: number };
  /** The degree every block is built at: 1, its edges straight, and up. */
  degree: number;
}

/** Every edge's curve at the blocking's degree, for drawing it. */
export interface EdgeCurves {
  degree: number;
  /** How many points each edge is drawn through, ends included. */
  samples: number;
  edges: {
    /** The edge's name. */
    edge: number;
    /** `samples` points along it, from its first end to its second, in
     *  model coordinates. */
    points: [number, number, number][];
    degree: number;
    knots: number[];
    control: [number, number, number][];
    weights: number[];
    /** On nothing: its inside control points may be moved by hand. */
    free: boolean;
  }[];
}

/** Every face's patch at the blocking's degree, sampled, for drawing it. */
export interface FacePatches {
  degree: number;
  /** How many points along each of a patch's two directions. */
  samples: number;
  faces: {
    /** The face's name. */
    face: number;
    /** The nodes at the patch's corners `(0, 0)`, `(1, 0)`, `(1, 1)` and
     *  `(0, 1)`. */
    corners: [number, number, number, number];
    /** `samples` squared points, `u` the outer direction, in model
     *  coordinates. */
    points: [number, number, number][];
    /** Its control net: `counts[0]` by `counts[1]` points, row by row
     *  along `u`. */
    counts: [number, number];
    control: [number, number, number][];
    /** Whether it has been made other than its edges' Coons patch. */
    shaped: boolean;
    free: boolean;
  }[];
}

/** Every block's volume at the blocking's degree, for its control net. */
export interface BlockVolumes {
  degree: number;
  blocks: {
    block: number;
    /** Its control lattice, `counts[0]` × `counts[1]` × `counts[2]`,
     *  row-major, the last index fastest. */
    counts: [number, number, number];
    control: [number, number, number][];
    shaped: boolean;
  }[];
}

/** One edge of a sheet, and the way round a cut parameter would run on it. */
export interface SheetEdge {
  id: number;
  from: [number, number, number];
  to: [number, number, number];
}

/** The chord through a face: what to draw, and what is at stake. */
export type Chord =
  | { ok: true; edges: SheetEdge[]; blocks: number }
  | { ok: false; error: string };

/** What one layer of blocks is made of, and the layers beside it.
 *
 *  A different question from `Sheet`, which says what a cut would touch.
 *  `beside` has two entries, in no particular order, either of which may
 *  be null where that side of the layer is the model's surface. */
export type SheetCells =
  | {
      ok: true;
      /** The edge this layer answers to — the least of its sheet's — so
       *  that two readings of the same layer agree on which it is. */
      sheet: number;
      nodes: number[];
      edges: number[];
      faces: number[];
      blocks: number[];
      beside: [number | null, number | null];
    }
  | { ok: false; error: string };

export type Sheet =
  | {
      ok: true;
      edges: SheetEdge[];
      blocks: number;
      /** How many segments it is divided into when meshed. */
      segments: number;
    }
  | { ok: false; error: string };

/**
 * The same session as JSON, which is what the interpreter speaks.
 *
 * Lua asks for the nodes in the middle of a `for` loop; the call cannot be
 * unwound into a promise, and it has no use for the typed shapes above —
 * it turns JSON into Lua tables itself.
 */
export interface Direct {
  apply(command: string): string;
  /** A read by name: `nodes`, `edges`, `faces`, `blocks`, `stats`,
   *  `entities`, `sheet`, `vtk`, `script`. */
  query(kind: string, arg: string): string;
}

/** The measures of a cell the kernel knows, by the names it takes. */
export type Metric = "scaled_jacobian" | "skewness" | "aspect_ratio";

/** The two kinds of cell a mesh's quality is read of: the hexahedra of the
 *  blocks, and the quadrangles of the faces that bound no block. */
export type Cells = "hexes" | "quads";

/** How good a mesh is under one metric, as the kernel measures it. */
export interface Quality {
  /** Which mesh this is about, as `stats().mesh.generation` counts them. */
  generation: number;
  /** Which kind of cell this is of. */
  of: Cells;
  /** How many of each kind the mesh has. */
  hexes: number;
  quads: number;
  metric: Metric;
  /** The metric's name, as a reader is shown it. */
  label: string;
  /** True for the scaled Jacobian; the other two are better lower. */
  higher_is_better: boolean;
  cells: number;
  min: number;
  max: number;
  mean: number;
  /** Cells turned inside out, whatever the metric. */
  inverted: number;
  /** The worst cell by this metric: where it is in model coordinates, and
   *  its block. */
  worst: {
    cell: number;
    /** The block a hexahedron is in, or the face a quadrangle is on. */
    block?: number;
    face?: number;
    value: number;
    center: [number, number, number];
    /** Corner to opposite corner. */
    size: number;
  } | null;
  /** The thresholds counted, and how many cells are worse than each:
   *  below it for the scaled Jacobian, at or above it otherwise. */
  thresholds: number[];
  beyond: number[];
  /** Where each histogram bin starts; the last runs to the end of the
   *  metric's range. */
  bins: number[];
  histogram: number[];
  /** The worst blocks — or faces, for quadrangles — worst first. */
  blocks: {
    block?: number;
    face?: number;
    worst: number;
    inverted: number;
    cells: number;
  }[];
}

/** A gap between the mesh and the geometry: where, how far, and how big
 *  the cells are there. */
export interface Gap {
  at: [number, number, number];
  distance: number;
  size: number;
}

/** How faithfully a mesh follows its geometry, as the kernel measures it. */
export interface Fidelity {
  /** Which mesh this is about, as `stats().mesh.generation` counts them. */
  generation: number;
  /** The tolerance, as a share of the local element size. */
  share: number;
  /** Every node of the skin, to the nearest surface. */
  skin: { nodes: number; max: number; mean: number; beyond: number };
  /** Every vertex and triangle middle of the geometry, to the skin. */
  geometry: {
    samples: number;
    max: number;
    beyond: number;
    surfaces: { tag: number; max: number; beyond: number }[];
  };
  /** The curves with mesh edges along them, and those without. */
  curves: {
    checked: number;
    followed: number;
    missed: { tag: number; max: number; beyond: number; samples: number }[];
  };
  /** The corners with a mesh node on them, and those without. */
  corners: {
    checked: number;
    missed: { tag: number; at: [number, number, number]; distance: number }[];
  };
  /** The worst gap beyond the tolerance, and what it is a gap of. */
  worst: (Gap & { what: string }) | null;
  /** What is missed, in model coordinates, to be drawn. */
  overlay: {
    segments: number[][];
    triangles: number[][];
    /** Every sample of the geometry off the mesh. */
    points: [number, number, number][];
  };
}

/** One group of blocks, as the kernel describes it. */
export interface Group {
  name: string;
  /** Which bit of a cell's group mask this one is. */
  bit: number;
  /** Written into the mesh as a variable of its own. */
  written: boolean;
  /** How many blocks are in it. */
  blocks: number;
  /** The entities of the geometry in it, hidden with it. */
  entities?: { dim: number; tag: number }[];
}

/** A plane of symmetry of the geometry, as the kernel finds it. */
export interface SymmetryPlane {
  /** Its number, from 1: what Lua's `gecko.mirror{ plane = n }` takes. */
  number: number;
  /** A mirror of the whole model, or the flat face a half was cut along. */
  kind: "mirror" | "cut";
  point: [number, number, number];
  normal: [number, number, number];
  /** How far off the model the farthest node reflects, as a share of its
   *  size: nought for a cut. */
  off: number;
  /** The surfaces in the plane. */
  surfaces: number[];
}

/** An entity of the geometry, as the kernel lists it. */
export interface Entity {
  dim: number;
  tag: number;
  /** The merge standing in for it: its pieces, and the joins it swallowed. */
  in?: { dim: number; tag: number };
  /** For a composite: what it is made of, whether it is a merge of the
   *  geometry, and what the kernel calls it. */
  members?: number[];
  merged?: boolean;
  name?: string;
}

export interface Kernel {
  /** The same session, as JSON: the door Lua goes through. */
  readonly direct: Direct;
  apply(command: Record<string, unknown>): Reply;
  view(): Uint8Array;
  /** The nodes alone, for a command that moved one and made nothing.
   *
   *  A tenth of the bytes of a view and a twentieth of the time, at the
   *  price of being right about nodes only — so it is asked for after a
   *  move and never instead of a view that something else changed. */
  nodes(): Uint8Array;
  /** The geometry, in a buffer of its own. Asked for only when the
   *  generation in `stats` says it has changed. */
  geometry(): Uint8Array;
  /** The mesh's skin, on the same terms. Empty until something has been
   *  meshed, and empty again as soon as an edit throws it away. */
  mesh(): Uint8Array;
  /** Look at the mesh through a section, `[nx, ny, nz, d]` in model
   *  coordinates: the cells whose middle is beyond `n · x = d`, on the side
   *  `n` points to, are left out of `mesh()` and `skinScores()`, and the
   *  skin is what is left's. `null` shows it whole. */
  setSection(section: [number, number, number, number] | null): void;
  /** Every face of every cell whose figure under `metric` is at least
   *  `from` and below `to`, the worst first, in the mesh buffer's encoding:
   *  the cells to look at, inside the mesh as well as on its skin. Either
   *  end may be infinite. */
  cellsIn(cells: Cells, metric: Metric, from: number, to: number): Uint8Array;
  /** The skin's score under `metric`, one per quadrangle of `mesh()`: one
   *  perfect, nought as bad as the metric goes, below nought inside out. */
  skinScores(metric: Metric): Float32Array;
  /** How good the mesh is under `metric`, the scaled Jacobian when none is
   *  named, or null if there is no mesh. */
  quality(metric?: Metric, cells?: Cells): Quality | null;
  /** How faithfully the mesh follows the geometry, with the tolerance a
   *  share of the local element size; null without both. */
  fidelity(share: number): Fidelity | null;
  /** The mesh as a VTK legacy file, or null if there is none. */
  vtk(): string | null;
  stats(): Stats;
  /** Every edge's curve, or null at degree 1, where every edge is its
   *  chord. Asked for with the view when the degree is above 1. */
  edgeCurves(): EdgeCurves | null;
  /** Every face's patch, or null at degree 1, where every face is the
   *  bilinear one of its corners. Asked for with the view, as the curves
   *  are. */
  facePatches(): FacePatches | null;
  /** Every block's volume, or null at degree 1. Asked for only when a
   *  block's control net is to be drawn. */
  blockVolumes(): BlockVolumes | null;
  /** The sheet of hexahedra through an edge. A question, not a change. */
  sheet(edge: number): Sheet;

  /** What that layer is made of, and the layers lying against it — what it
   *  takes to show one layer on its own and to step to the next. */
  sheetCells(edge: number): SheetCells;

  /** The chord of blocks through a face, named as a click names it. Also a
   *  question: nothing is removed or pillowed by asking. */
  chord(face: number, block: number): Chord;

  /** Which components are **patches** — open sheets of faces — rather than
   *  blocks. What `Del` needs to know to take the right thing away. */
  patches(): number[];

  /** The groups of blocks: what each is called, which bit of a cell's mask
   *  it is, whether it is written into the mesh, and how many blocks are
   *  in it. */
  groups(): Group[];

  /** Every entity of the geometry, with the merge that took it, if one
   *  did: what a click on one piece of a merge has to light. */
  entities(): Entity[];

  /** Which version of gecko this is: the kernel's own, so it cannot
   *  disagree with the release it was built from. */
  version(): string;
  /** The session as a Lua script: what it would take to arrive here. */
  script(): string;
  /** The geometry's planes of symmetry, numbered; none without one. A
   *  mirror is a plane the model is its own image in to within `tolerance`
   *  of its size — the kernel's default when not given. */
  planes(tolerance?: number): SymmetryPlane[];
  /** The block structure as a `.gblock` file: the blocks, their segments,
   *  grading and groups, and nothing about the geometry. */
  blockingFile(): string;
}
