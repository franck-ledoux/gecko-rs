//! Lua for the page.
//!
//! The interpreter rides **beside** the kernel rather than inside it: mlua
//! builds for `wasm32-unknown-emscripten` and the kernel is built by
//! wasm-bindgen for `wasm32-unknown-unknown`, and those two cannot be
//! linked into one module. So there are two modules and JavaScript between
//! them — which is exactly the four-method boundary [`gecko_lua::Kernel`]
//! was drawn at, and the reason it was drawn there.
//!
//! Everything above those four methods is the same code the terminal runs.

#[cfg(target_os = "emscripten")]
mod page {
    use std::cell::RefCell;
    use std::ffi::{c_char, CStr, CString};
    use std::rc::Rc;

    use gecko_lua::Kernel as _;
    use mlua::Lua;

    // Answered in JavaScript; see `host.js`. Each returns a string this side
    // owns and frees, or null.
    extern "C" {
        fn gecko_apply(command: *const c_char) -> *mut c_char;
        fn gecko_query(kind: *const c_char, arg: *const c_char) -> *mut c_char;
        fn gecko_read(path: *const c_char) -> *mut c_char;
        fn gecko_files() -> *mut c_char;
        fn gecko_write(path: *const c_char, text: *const c_char) -> *mut c_char;
    }

    /// A session in the other module, reached through JavaScript.
    struct Web;

    impl gecko_lua::Kernel for Web {
        fn apply(&self, command: &str) -> String {
            unsafe { answer(gecko_apply(send(command).as_ptr())) }.unwrap_or_default()
        }

        fn query(&self, kind: &str, arg: &str) -> String {
            let (kind, arg) = (send(kind), send(arg));
            unsafe { answer(gecko_query(kind.as_ptr(), arg.as_ptr())) }
                .unwrap_or("null".to_string())
        }

        fn read(&self, path: &str) -> Result<String, String> {
            // The host answers with the file, or with nothing at all when
            // it has no files to give — a page served from anywhere but
            // the local binary. The two are worth telling apart in the
            // message, because what to do about them is not the same and
            // the page cannot tell which it is: a static host's 404 and a
            // missing file's 404 are the same 404.
            unsafe { answer(gecko_read(send(path).as_ptr())) }.ok_or_else(|| {
                format!(
                    "{path}: no such file. A page has no paths: drop the file on the \
                     window — or open it with the toolbar — and a script can open it by \
                     name from then on. `gecko.files()` lists the ones it is holding. A \
                     page served by `gecko` reads the folder it was started in as well."
                )
            })
        }

        /// What the page is holding, one name per line.
        fn files(&self) -> Vec<String> {
            unsafe { answer(gecko_files()) }
                .unwrap_or_default()
                .lines()
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect()
        }

        fn write(&self, path: &str, text: &str) -> Result<(), String> {
            let (path, text) = (send(path), send(text));
            match unsafe { answer(gecko_write(path.as_ptr(), text.as_ptr())) } {
                Some(trouble) if !trouble.is_empty() => Err(trouble),
                _ => Ok(()),
            }
        }
    }

    fn send(text: &str) -> CString {
        CString::new(text).unwrap_or_default()
    }

    /// A string JavaScript allocated for us, taken and freed.
    unsafe fn answer(from: *mut c_char) -> Option<String> {
        if from.is_null() {
            return None;
        }
        let text = CStr::from_ptr(from).to_string_lossy().into_owned();
        free(from as *mut _);
        Some(text)
    }

    extern "C" {
        fn free(p: *mut std::ffi::c_void);
    }

    thread_local! {
        /// One interpreter for the life of the page, so that what a line
        /// defines the next line can use — which is what makes it a console
        /// rather than a series of unrelated scripts.
        static LUA: RefCell<Option<Lua>> = const { RefCell::new(None) };
    }

    thread_local! {
        /// A chunk paused on a mesh smoothing, for the page to step and then
        /// resume: see [`lua_go_on`].
        static PAUSED: RefCell<Option<mlua::Thread>> = const { RefCell::new(None) };
    }

    /// What a paused chunk asks the page to do before it goes on.
    const SMOOTHING: &str = "smooth_mesh";

    /// `gecko.smooth_mesh` in the page. A script runs as a coroutine, and
    /// smoothing a mesh of millions of cells in one call held the page for
    /// minutes with nothing drawn: here the smoothing is set up stepwise and
    /// the script waits, while the page runs it a slice at a time — drawing
    /// between slices, Esc ending it at the end of its round, as the key
    /// does — and comes back with what it said. Called where it cannot
    /// wait, it runs whole, as in the terminal.
    const SMOOTH_MESH: &str = r#"
local whole, begin = gecko.smooth_mesh, gecko.begin_smooth_mesh
gecko.begin_smooth_mesh = nil
gecko.smooth_mesh = function(options)
  if not coroutine.isyieldable() then return whole(options) end
  begin(options)
  return coroutine.yield("smooth_mesh")
end
"#;

    thread_local! {
        /// What `print` wrote while the last chunk ran.
        static PRINTED: RefCell<String> = const { RefCell::new(String::new()) };
    }

    fn interpreter() -> mlua::Result<()> {
        LUA.with(|cell| {
            if cell.borrow().is_some() {
                return Ok(());
            }
            let lua = Lua::new();
            gecko_lua::open(&lua, Rc::new(Web) as Rc<dyn gecko_lua::Kernel>)?;
            // `print` goes to the console's scrollback rather than to a
            // terminal nobody is looking at.
            let print = lua.create_function(|lua, args: mlua::Variadic<mlua::Value>| {
                let mut line = String::new();
                for (i, value) in args.iter().enumerate() {
                    if i > 0 {
                        line.push('\t');
                    }
                    line.push_str(
                        &lua.coerce_string(value.clone())?
                            .map_or_else(|| format!("{value:?}"), |s| s.to_string_lossy()),
                    );
                }
                PRINTED.with(|out| {
                    let mut out = out.borrow_mut();
                    out.push_str(&line);
                    out.push('\n');
                });
                Ok(())
            })?;
            lua.globals().set("print", print)?;
            // The smoothing set up and not run, for `SMOOTH_MESH` to wait on.
            let begin = lua.create_function(|_, options: Option<mlua::Table>| {
                let mut command = serde_json::json!({ "op": "smooth_mesh", "stepwise": true });
                if let Some(options) = options {
                    for pair in options.pairs::<String, mlua::Value>() {
                        let (key, value) = pair?;
                        let value = match (key.as_str(), value) {
                            ("rounds", mlua::Value::Integer(n)) => serde_json::json!(n),
                            ("share", mlua::Value::Number(x)) => serde_json::json!(x),
                            ("share", mlua::Value::Integer(n)) => serde_json::json!(n),
                            ("rounds" | "share", other) => {
                                return Err(mlua::Error::external(format!(
                                    "{key} of smooth_mesh is a number, not {}",
                                    other.type_name()
                                )))
                            }
                            _ => {
                                return Err(mlua::Error::external(format!(
                                    "\"{key}\" is not an option of smooth_mesh: its options \
                                     are rounds, share"
                                )))
                            }
                        };
                        command[key] = value;
                    }
                }
                let reply: serde_json::Value =
                    serde_json::from_str(&Web.apply(&command.to_string()))
                        .map_err(mlua::Error::external)?;
                if reply["ok"].as_bool() != Some(true) {
                    return Err(mlua::Error::external(
                        reply["error"].as_str().unwrap_or("refused").to_string(),
                    ));
                }
                Ok(())
            })?;
            let gecko: mlua::Table = lua.globals().get("gecko")?;
            gecko.set("begin_smooth_mesh", begin)?;
            lua.load(SMOOTH_MESH).exec()?;
            *cell.borrow_mut() = Some(lua);
            Ok(())
        })
    }

    /// Run a chunk, and say what happened as JSON: what it came to, what
    /// went wrong, or — `"pending": "smooth_mesh"` — that it waits on a
    /// mesh smoothing the page is to step and then [`lua_go_on`] it.
    ///
    /// # Safety
    /// `code` is a NUL-terminated string. The answer is this caller's to free.
    #[no_mangle]
    pub unsafe extern "C" fn lua_run(code: *const c_char) -> *mut c_char {
        let source = CStr::from_ptr(code).to_string_lossy().into_owned();
        reply(run(&source))
    }

    /// Go on with the chunk paused on a mesh smoothing, `said` being what
    /// the smoothing came to — what `gecko.smooth_mesh` gives back.
    ///
    /// # Safety
    /// `said` is a NUL-terminated string. The answer is this caller's to free.
    #[no_mangle]
    pub unsafe extern "C" fn lua_go_on(said: *const c_char) -> *mut c_char {
        let said = CStr::from_ptr(said).to_string_lossy().into_owned();
        let answer = match PAUSED.with(|p| p.borrow_mut().take()) {
            Some(thread) => step(thread, mlua::MultiValue::new(), Some(said)),
            None => Err(mlua::Error::external("there is no script waiting")),
        };
        reply(answer)
    }

    /// What a chunk came to, for the page.
    enum Ran {
        Done(Option<String>),
        Waiting,
    }

    fn reply(ran: mlua::Result<Ran>) -> *mut c_char {
        let answer = match ran {
            Ok(Ran::Done(value)) => {
                serde_json::json!({ "ok": true, "value": value, "out": taken() })
            }
            Ok(Ran::Waiting) => {
                serde_json::json!({ "ok": true, "pending": SMOOTHING, "out": taken() })
            }
            Err(e) => serde_json::json!({ "ok": false, "error": e.to_string(), "out": taken() }),
        };
        CString::new(answer.to_string())
            .unwrap_or_default()
            .into_raw()
    }

    fn taken() -> String {
        PRINTED.with(|out| std::mem::take(&mut *out.borrow_mut()))
    }

    /// A chunk's value, if it has one.
    ///
    /// Tried as an expression first, so that typing `gecko.stats()` shows the
    /// answer rather than nothing — the thing every console does and nobody
    /// thinks about until it is missing.
    fn run(source: &str) -> mlua::Result<Ran> {
        interpreter()?;
        if PAUSED.with(|p| p.borrow().is_some()) {
            return Err(mlua::Error::external(
                "a script is still running — it waits on a mesh smoothing, which Esc ends",
            ));
        }
        LUA.with(|cell| {
            let borrowed = cell.borrow();
            let lua = borrowed.as_ref().expect("an interpreter");
            let chunk = match lua.load(format!("return {source}")).into_function() {
                Ok(f) => f,
                Err(_) => lua.load(source).into_function()?,
            };
            step(lua.create_thread(chunk)?, mlua::MultiValue::new(), None)
        })
    }

    /// Run a chunk's coroutine on, until it ends or waits again.
    fn step(
        thread: mlua::Thread,
        args: mlua::MultiValue,
        said: Option<String>,
    ) -> mlua::Result<Ran> {
        let value: mlua::Value = match said {
            Some(said) => thread.resume(said)?,
            None => thread.resume(args)?,
        };
        if thread.status() == mlua::thread::ThreadStatus::Resumable {
            PAUSED.with(|p| *p.borrow_mut() = Some(thread));
            return Ok(Ran::Waiting);
        }
        LUA.with(|cell| {
            let borrowed = cell.borrow();
            let lua = borrowed.as_ref().expect("an interpreter");
            Ok(Ran::Done(match value {
                mlua::Value::Nil => None,
                other => Some(show(lua, &other, 0)),
            }))
        })
    }

    /// How many entries of a table are printed before the rest is elided.
    /// A stats table has nine fields and is worth printing whole; a list of
    /// ten thousand nodes is not.
    const SHOWN: usize = 24;

    /// A value, as a console prints one: tables opened out one level deep,
    /// because a table is what most of the reads answer with and `table:
    /// 0x…` tells nobody anything.
    ///
    /// List entries come out in index order, named fields after them in
    /// **name** order. `pairs` hands the named ones over in hash order, so
    /// without that a table prints differently from one run to the next and
    /// a field seems to move when an unrelated one is added — which is how
    /// `blocks` fell off the end of `gecko.stats()`.
    fn show(lua: &Lua, value: &mlua::Value, depth: usize) -> String {
        match value {
            mlua::Value::Table(t) if depth < 2 => {
                let mut items: Vec<String> = Vec::new();
                let mut named: Vec<(String, String)> = Vec::new();
                let mut rest = false;
                for pair in t.clone().pairs::<mlua::Value, mlua::Value>().flatten() {
                    if items.len() + named.len() == SHOWN {
                        rest = true;
                        break;
                    }
                    let (key, item) = pair;
                    let shown = show(lua, &item, depth + 1);
                    match key {
                        mlua::Value::Integer(_) => items.push(shown),
                        other => named.push((
                            lua.coerce_string(other)
                                .ok()
                                .flatten()
                                .map_or_else(|| "?".to_string(), |s| s.to_string_lossy()),
                            shown,
                        )),
                    }
                }
                named.sort_by(|a, b| a.0.cmp(&b.0));
                let mut parts = items;
                parts.extend(
                    named
                        .into_iter()
                        .map(|(key, shown)| format!("{key} = {shown}")),
                );
                if rest {
                    parts.push("…".to_string());
                }
                format!("{{{}}}", parts.join(", "))
            }
            mlua::Value::String(s) => s.to_string_lossy(),
            other => lua
                .coerce_string(other.clone())
                .ok()
                .flatten()
                .map_or_else(|| format!("{other:?}"), |s| s.to_string_lossy()),
        }
    }
}

/// Nothing to run: the module above is linked into a page, and its entry
/// points are the functions JavaScript calls. On any other target it is
/// not compiled at all — there is no `--js-library` to answer its four
/// imports, and a linker is right to say so.
fn main() {}
