/** The buffers the kernel hands the page, read back, and refused when they
 *  are not what they say. */

import { describe, expect, it } from "vitest";
import { decodeGeometry, decodeMesh, decodeNodes } from "../../src/decode";

/** A header: magic, version, a center, then the counts. */
function header(
  magic: number,
  version: number,
  counts: number[],
  size: number,
) {
  const out = new DataView(new ArrayBuffer(size));
  out.setUint32(0, magic, true);
  out.setUint32(4, version, true);
  [1, 2, 3].forEach((c, k) => out.setFloat64(8 + 8 * k, c, true));
  counts.forEach((n, k) => out.setUint32(32 + 4 * k, n, true));
  return out;
}

const NODES = 0x314e_4b47;
const GEOMETRY = 0x3147_4b47;
const MESH = 0x314d_4b47;

describe("the nodes buffer", () => {
  it("is read back column by column", () => {
    // Two nodes, forty bytes apiece after a header of thirty-six.
    const data = header(NODES, 1, [2], 36 + 2 * 40);
    const column = (k: number) => 36 + k * 4 * 2;
    data.setFloat32(column(0), 0.5, true);
    data.setFloat32(column(0) + 20, -2, true);
    data.setUint32(column(3), 7, true);
    data.setInt32(column(4), 1, true);
    data.setInt32(column(5) + 4, -3, true);
    data.setUint32(column(6) + 4, 1, true);
    data.setUint32(column(9) + 4, 1, true);
    // Not on an eight-byte boundary: copied before it is viewed.
    const backing = new Uint8Array(4 + data.byteLength);
    backing.set(new Uint8Array(data.buffer), 4);
    const view = decodeNodes(backing.subarray(4));
    expect(view.center).toEqual([1, 2, 3]);
    expect([...view.positions]).toEqual([0.5, 0, 0, 0, 0, -2]);
    expect([...view.names]).toEqual([7, 0]);
    expect([...view.classDim]).toEqual([1, 0]);
    expect([...view.classTag]).toEqual([0, -3]);
    expect([...view.frozen]).toEqual([0, 1]);
    expect([...view.loose]).toEqual([0, 1]);
  });

  it("is refused when it is not one", () => {
    expect(() => decodeNodes(new Uint8Array(8))).toThrow(
      "shorter than a header",
    );
    const bytes = (d: DataView) => new Uint8Array(d.buffer);
    expect(() => decodeNodes(bytes(header(0, 1, [0], 36)))).toThrow(
      "bad magic",
    );
    expect(() => decodeNodes(bytes(header(NODES, 2, [0], 36)))).toThrow(
      "version 2 not understood",
    );
    expect(() => decodeNodes(bytes(header(NODES, 1, [1], 36)))).toThrow(
      "header declares 76 bytes, buffer holds 36",
    );
  });
});

describe("the geometry and mesh buffers", () => {
  it("are refused when they are short, or say more than they hold", () => {
    const bytes = (d: DataView) => new Uint8Array(d.buffer);
    expect(() => decodeGeometry(new Uint8Array(8))).toThrow(
      "geometry buffer: 8 bytes is shorter than a header",
    );
    expect(() =>
      decodeGeometry(bytes(header(GEOMETRY, 1, [1, 0, 0, 0], 48))),
    ).toThrow("geometry buffer: header declares");
    expect(() => decodeMesh(new Uint8Array(8))).toThrow(
      "mesh buffer: 8 bytes is shorter than a header",
    );
    expect(() => decodeMesh(bytes(header(MESH, 2, [0, 1], 40)))).toThrow(
      "mesh buffer: header declares",
    );
  });
});
