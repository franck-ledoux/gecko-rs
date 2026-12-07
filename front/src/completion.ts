/**
 * What the console needs to complete a word and to say what a function
 * does — the reading of the line, kept apart from the page so it can be
 * tested without one.
 *
 * The names themselves come from the interpreter, never from a list kept
 * here: a list would fall behind the API the first time a function was
 * added, and the interpreter cannot.
 */

/** The dotted word the cursor is at the end of: `gecko.sh` → the table
 *  `gecko`, and `sh` to go on from. `null` when there is no word there. */
export function wordAt(
  before: string,
): { path: string; prefix: string; word: string } | null {
  const m = before.match(/[A-Za-z_][\w.]*$/);
  if (!m) return null;
  const word = m[0];
  // `a..b` and `1.5` are not names of anything.
  if (word.includes("..")) return null;
  const dot = word.lastIndexOf(".");
  return dot < 0
    ? { path: "", prefix: word, word }
    : { path: word.slice(0, dot), prefix: word.slice(dot + 1), word };
}

/** The Lua that lists what a table holds under a prefix: one name a line,
 *  sorted, a table's name with a dot after it. Built from the two words
 *  as Lua strings; they are made of letters, digits, `_` and `.` only. */
export function completionChunk(path: string, prefix: string): string {
  const quote = (s: string) => JSON.stringify(s);
  return (
    "(function(path, pre) " +
    "local t = _G " +
    'for k in path:gmatch("[^.]+") do t = rawget(t, k) if type(t) ~= "table" then return "" end end ' +
    "local out = {} " +
    "for k, v in pairs(t) do " +
    'if type(k) == "string" and k:match("^[%a_][%w_]*$") and k:sub(1, #pre) == pre then ' +
    'out[#out + 1] = k .. (type(v) == "table" and "." or "") end end ' +
    'table.sort(out) return table.concat(out, "\\n") ' +
    `end)(${quote(path)}, ${quote(prefix)})`
  );
}

/** The longest start every one of them shares. */
export function commonPrefix(words: string[]): string {
  if (words.length === 0) return "";
  let common = words[0];
  for (const w of words.slice(1)) {
    let k = 0;
    while (k < common.length && k < w.length && common[k] === w[k]) k++;
    common = common.slice(0, k);
  }
  return common;
}

/**
 * The `gecko` function the cursor is about: the name just typed,
 * `gecko.show_sheet|`, or the innermost call still open round it,
 * `gecko.show_sheet(12, { mode = |`.
 */
export function calledHere(before: string): string | null {
  const typed = before.match(/gecko\.([A-Za-z_]\w*)$/);
  if (typed) return typed[1];
  let depth = 0;
  for (let i = before.length - 1; i >= 0; i--) {
    const c = before[i];
    if (c === ")" || c === "}") depth++;
    else if (c === "(" || c === "{") {
      if (depth > 0) {
        depth--;
        continue;
      }
      const call = before.slice(0, i).match(/gecko\.([A-Za-z_]\w*)\s*$/);
      if (call) return call[1];
    }
  }
  return null;
}

/** What `gecko.help(name)` answers, taken apart: the call, what it does,
 *  and the page of the guide. */
export interface Described {
  call: string;
  what: string;
  link: string;
}

export function described(text: string): Described | null {
  const lines = text.split("\n");
  if (lines.length < 3) return null;
  const link = lines[lines.length - 1];
  if (!/^https?:\/\//.test(link)) return null;
  return { call: lines[0], what: lines.slice(1, -1).join(" "), link };
}
