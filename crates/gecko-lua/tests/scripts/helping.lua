-- gecko.help: every function of the table says how it is called and what
-- it does, and nothing is described that is not there.

local described = {}
for line in gecko.help():gmatch("[^\n]+") do
  local name = line:match("^([%w_]+)  ")
  if name then
    described[name] = true
    assert(gecko[name], "gecko.help describes gecko." .. name .. ", which is not there")
  end
end
for name in pairs(gecko) do
  assert(described[name], "gecko." .. name .. " has no help: add it to crates/gecko-lua/src/help.rs")
end

-- One: the call, what it does, the page.
local one = gecko.help("split_sheet")
assert(one == "gecko.split_sheet(edge, at)\n" ..
  "Cut the sheet through an edge in two, at `at` along it, from 0 to 1.\n" ..
  "https://franck-ledoux.github.io/gecko-rs/user-guide/sheets/#cutting", one)
-- By the function itself, or with the table's name in front.
assert(gecko.help(gecko.split_sheet) == one)
assert(gecko.help("gecko.split_sheet") == one)

-- A name that is none says what it could have been.
local ok, err = pcall(gecko.help, "show")
assert(not ok and tostring(err):find("there is no gecko.show; did you mean ", 1, true)
  and tostring(err):find("show_sheet", 1, true), tostring(err))
ok, err = pcall(gecko.help, print)
assert(not ok and tostring(err):find("that function is not one of gecko's", 1, true), tostring(err))
