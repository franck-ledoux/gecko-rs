/** Files as a page reaches them, pictures and text as it hands them over,
 *  and what the console's interpreter says when a chunk cannot run. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { keep, kept, read, write } from "../../src/files";
import { dataUrlToBlob, fileName, save, shotName } from "../../src/capture";
import { Interpreter } from "../../src/lua";

/** An `XMLHttpRequest` that answers as told, and remembers what it was
 *  asked. `null` for a request that throws: no server at all. */
function answering(
  reply: { status: number; text?: string; gecko: boolean } | null,
) {
  const asked: { method: string; url: string; body?: string }[] = [];
  class Fake {
    status = reply?.status ?? 0;
    responseText = reply?.text ?? "";
    private method = "";
    private url = "";
    open(method: string, url: string) {
      this.method = method;
      this.url = url;
    }
    send(body?: string) {
      asked.push({ method: this.method, url: this.url, body });
      if (reply === null) throw new Error("no server");
    }
    getResponseHeader(name: string) {
      return reply?.gecko && name === "x-gecko-file" ? "1" : null;
    }
  }
  vi.stubGlobal("XMLHttpRequest", Fake);
  return asked;
}

/** A document that records the downloads it is handed. */
function downloads() {
  const saved: string[] = [];
  const document = {
    body: { appendChild: () => {} },
    createElement: () => {
      const link = {
        href: "",
        download: "",
        click: () => saved.push(link.download),
        remove: () => {},
      };
      return link;
    },
  };
  vi.stubGlobal("document", document);
  return { saved, document: document as unknown as Document };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:x");
  vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {});
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("files the reader handed the page", () => {
  it("are kept by name and found by the last part of a path", () => {
    answering(null);
    keep("handed.msh", "$MeshFormat");
    expect(kept()).toContain("handed.msh");
    expect(read("handed.msh")).toBe("$MeshFormat");
    expect(read("data/handed.msh")).toBe("$MeshFormat");
    expect(read("C:\\data\\handed.msh")).toBe("$MeshFormat");
  });
});

describe("reading through gecko", () => {
  it("takes only what gecko answers", () => {
    const asked = answering({ status: 200, text: "body", gecko: true });
    expect(read("a b.msh")).toBe("body");
    expect(asked[0]).toEqual({
      method: "GET",
      url: "file?path=a%20b.msh",
      body: undefined,
    });
  });

  it("is nothing from a static host, a missing file or no server", () => {
    answering({ status: 200, text: "<html>", gecko: false });
    expect(read("cylinder.msh")).toBeNull();
    answering({ status: 404, gecko: true });
    expect(read("cylinder.msh")).toBeNull();
    answering(null);
    expect(read("cylinder.msh")).toBeNull();
  });
});

describe("writing", () => {
  it("through gecko says nothing when it worked, and why when it did not", () => {
    const { saved } = downloads();
    const asked = answering({ status: 200, gecko: true });
    expect(write("out.vtk", "text")).toBe("");
    expect(asked[0].method).toBe("PUT");
    expect(asked[0].body).toBe("text");
    answering({ status: 403, text: "not allowed", gecko: true });
    expect(write("out.vtk", "text")).toBe("not allowed");
    answering({ status: 500, gecko: true });
    expect(write("out.vtk", "text")).toBe("could not write out.vtk");
    expect(saved).toEqual([]);
  });

  it("is a download when there is nowhere to write", () => {
    const { saved } = downloads();
    answering(null);
    expect(write("dir/out.vtk", "text")).toBe("");
    answering({ status: 200, gecko: false });
    expect(write("", "text")).toBe("");
    answering({ status: 404, gecko: true });
    expect(write("x\\y.lua", "text")).toBe("");
    expect(saved).toEqual(["out.vtk", "gecko.txt", "y.lua"]);
    vi.runAllTimers();
    expect(URL.revokeObjectURL).toHaveBeenCalledTimes(3);
  });
});

describe("pictures", () => {
  it("are named by when they were taken", () => {
    const at = new Date(2026, 9, 9, 18, 30, 12);
    expect(shotName(at)).toBe("gecko-2026-10-09-183012.png");
    expect(fileName(at, "msh")).toBe("gecko-2026-10-09-183012.msh");
  });

  it("leave as the bytes behind their data URL", async () => {
    const blob = dataUrlToBlob("data:image/png;base64,AAEC");
    expect(blob.type).toBe("image/png");
    expect([...new Uint8Array(await blob.arrayBuffer())]).toEqual([0, 1, 2]);
    expect(dataUrlToBlob("data:;base64,AA==").type).toBe(
      "application/octet-stream",
    );
    const { saved, document } = downloads();
    save("data:image/png;base64,AAEC", "shot.png", document);
    expect(saved).toEqual(["shot.png"]);
  });
});

describe("the console's interpreter", () => {
  // Built round its module, which is all `run` uses.
  const over = (ccall: () => string) =>
    new (Interpreter as unknown as new (m: unknown) => Interpreter)({ ccall });

  it("hands back what a chunk came to", () => {
    const lua = over(() =>
      JSON.stringify({ ok: true, out: "hi\n", value: "3" }),
    );
    expect(lua.run("print('hi') return 3")).toEqual({
      ok: true,
      out: "hi\n",
      value: "3",
    });
  });

  it("never throws: what went wrong is part of the answer", () => {
    const lua = over(() => {
      throw new Error("trapped");
    });
    expect(lua.run("x")).toEqual({
      ok: false,
      out: "",
      error: "Error: trapped",
    });
    expect(over(() => "not json").run("x").ok).toBe(false);
  });
});
