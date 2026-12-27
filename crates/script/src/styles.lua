-- How a whole document looks: letters, headings, cards, tables, paper and chart
-- colors, by one name. The colors of charts were checked for color blindness.
-- One style a line, because the list of them is read from here.
local STYLES = {
  clean = { about = "White, quiet, soft gray cards. How a document looks without a style" },
  classic = { about = "Serif letters, dark blue, thin lines. For printed reports", deep = "#17375e", font = "serif", accent = "#1f5f9e", color = "#1b2433", soft = "#5b6678", colors = { "#1f5f9e", "#c8622a", "#1f8f78", "#a0459b", "#b8860b", "#c0404d" }, head = { color = "#17375e", size = 1.05, under = "#17375e" }, card = { fill = "#ffffff", stroke = "#c9d2de", radius = 2 }, line = "#c9d2de" },
  editorial = { about = "Warm paper, serif headings, brick red. For stories and annual reviews", page = "#fbf7f0", accent = "#b4472f", color = "#2a2420", soft = "#6f635a", leading = 1.45, colors = { "#b4472f", "#1f7fa8", "#c08a1e", "#6a4cb0", "#3f8f3a", "#c2478a" }, head = { font = "serif", size = 1.25, bold = false, over = "#2a2420" }, card = { fill = "#f3ebdd", radius = 0 }, line = "#d9ccb8" },
  bold = { about = "Large headings, strong violet, filled tables. For pitches and one-page summaries", accent = "#5b2be0", color = "#17132b", soft = "#625c7a", colors = { "#5b2be0", "#e0662b", "#00a58a", "#d9a400", "#d6409f", "#2f7de1" }, head = { size = 1.35, bar = true }, card = { fill = "#f0ebff", radius = 16 }, table = { head_fill = "#5b2be0" }, line = "#ddd3fb" },
  calm = { about = "Soft green, round cards, room to breathe. For people and well-being", deep = "#14573a", accent = "#1f8a5b", color = "#20302a", soft = "#5d7068", leading = 1.45, gap = 18, colors = { "#1f8a5b", "#2f78c4", "#d0682a", "#c04f9a", "#a88f10", "#7a5ad0" }, head = { color = "#14573a" }, card = { fill = "#eef6f1", radius = 14 }, table = { zebra = "#f4f9f6" }, line = "#cfe3d8" },
  formal = { about = "Navy bands over square tables. For boards, banks and public offices", accent = "#0b3d6b", color = "#1a2230", soft = "#56617a", colors = { "#1f5f9e", "#c8622a", "#1f8f78", "#a0459b", "#b8860b", "#c0404d" }, head = { color = "#0b3d6b", size = 0.95, under = "#b9c6d6" }, card = { fill = "#eef2f7", stroke = "#d3dce7", radius = 0 }, table = { head_fill = "#0b3d6b", zebra = "#f3f6fa" }, line = "#b9c6d6" },
  compact = { about = "Small letters, little space, striped tables. For dashboards and much data", accent = "#257de0", size = 12, gap = 9, head = { size = 0.8 }, card = { fill = "#ffffff", stroke = "#dfe4ec", radius = 4, pad = 10 }, table = { size = 11, zebra = "#f6f8fb" }, line = "#dfe4ec" },
  sharp = { about = "Black, white and one red. Even letters in headings. For technical reports", accent = "#d7263d", color = "#121418", soft = "#5a5f69", colors = { "#d7263d", "#2277c4", "#c98a00", "#1f9d72", "#6f4fc4", "#c2478a" }, head = { font = "mono", size = 0.9, under = "#121418" }, card = { fill = "#ffffff", stroke = "#121418", radius = 0 }, table = { head_fill = "#121418" }, line = "#121418" },
  night = { about = "Light words on dark blue. For screens, not for printing", page = "#141a24", accent = "#3f8df0", color = "#e8ecf3", soft = "#a3aec0", colors = { "#3f8df0", "#d9732f", "#1fa587", "#c95fbf", "#c2901a", "#d9505a" }, head = { color = "#ffffff" }, card = { fill = "#1e2736", radius = 10 }, table = { zebra = "#19212e", head_fill = "#263349" }, line = "#343c4a" },
}
-- Whether the paper is dark, for colors that mean good and bad.
function _dark() local r, g, b = tostring(doc.page.color or ""):match("^#(%x%x)(%x%x)(%x%x)") return r ~= nil and tonumber(r, 16) * 0.3 + tonumber(g, 16) * 0.59 + tonumber(b, 16) * 0.11 < 110 end
local function named() local o = {} for k in pairs(STYLES) do o[#o + 1] = k end table.sort(o) return o end
function style(a, b)
  local t = args("style", "name", a, b)
  local s = t.name == nil and {} or STYLES[t.name] or fail("there is no style " .. tostring(t.name) .. ". There are " .. table.concat(named(), ", "))
  t.name = nil
  local own = t.accent
  for k, v in pairs(t) do
    if type(v) == "table" and type(s[k]) == "table" and k ~= "colors" then t[k] = merge(s[k], v) end
    if not ({ page = 1, font = 1, size = 1, leading = 1, color = 1, soft = 1, accent = 1, colors = 1, gap = 1, line = 1, head = 1, card = 1, table = 1 })[k] then fail("style has page, font, size, leading, color, soft, accent, colors, gap, line, head, card and table, but no " .. tostring(k)) end
  end
  t = merge(s, t)
  -- With a color of one's own the others stay, and what was filled with the old one gets the new.
  if own and s.accent then
    if t.colors == s.colors and s.colors then t.colors = _series(own, false, s.colors) end
    if t.table and t.table.head_fill == s.accent then t.table = merge(t.table, { head_fill = own }) end
    if s.card and s.card.fill and t.card.fill == s.card.fill and s.card.fill ~= "#ffffff" and not s.page then t.card = merge(t.card, { fill = mix(own, "#ffffff", 0.91) }) end
    if t.head and t.head.color == s.accent then t.head = merge(t.head, { color = own }) end
    if s.deep then
      local deep, head = mix(own, "#10141c", 0.4), merge(t.head, {})
      for _, k in ipairs{ "color", "under" } do if head[k] == s.deep then head[k] = deep end end
      t.head = head
    end
    if s.table and s.table.zebra and t.table.zebra == s.table.zebra and not s.page then t.table = merge(t.table, { zebra = mix(own, "#ffffff", 0.95) }) end
  end
  -- What the page says of itself stands.
  if t.page and doc.page.color == nil then doc.page.color = t.page end
  if t.font and doc.page.font == nil then doc.page.font = t.font end
  if t.gap and not spaced then gap = t.gap end
  for _, k in ipairs{ "size", "leading", "color", "soft", "accent", "colors", "head", "card", "table", "line" } do if t[k] ~= nil then look[k] = t[k] end end
end
