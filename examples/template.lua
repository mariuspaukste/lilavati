-- A template: the author builds it once, others fill in the exposed settings.
-- Open it in Customize to see the limited view.
local n = {}
local function add(kind, p) p.kind = kind n[#n + 1] = p end
local white = "#ffffff"

add("rect", { name = "Header", x = 0, y = 0, w = 794, h = 230, locked = true, bind = { fill = "setting.brand" } })
add("image", { name = "Logo", x = 56, y = 48, w = 72, h = 72, show = "setting.logo ~= ''", bind = { src = "setting.logo" },
  src = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=" })
add("text", { name = "Company", x = 56, y = 52, w = 500, size = 20, bold = true, fill = white, text = "{{ setting.company }}", bind = { x = "setting.logo ~= '' and 144 or 56", font = "setting.font" } })
add("text", { name = "Headline", x = 56, y = 130, w = 682, size = 38, bold = true, fill = white, text = "{{ setting.headline }}", bind = { font = "setting.font" } })
add("text", { name = "Intro", x = 56, y = 262, w = 682, size = 16, fill = "#444450", md = true, leading = 1.5, text = "{{ setting.intro }}" })

local plans = {
  { title = "Starter", price = 19, points = "- One user\n- Email help", star = false },
  { title = "Team", price = 49, points = "- Ten users\n- Phone help\n- Shared reports", star = true },
  { title = "Company", price = 129, points = "- Everyone\n- Own manager\n- Training day", star = false },
}
for i, p in ipairs(plans) do
  add("component", { use = "Plan", x = 56 + (i - 1) * 234, y = 420, w = 214, h = 330, props = p })
end
add("text", { name = "Offer", x = 56, y = 790, w = 682, size = 17, bold = true, align = "center", show = "setting.discount > 0",
  text = "Order this month and save {{ fmt(setting.discount) }} %.", bind = { fill = "setting.brand" } })
add("rect", { name = "Footer", x = 0, y = 1043, w = 794, h = 80, fill = "#f3f4f7", locked = true })
add("text", { name = "Contact", x = 56, y = 1072, w = 682, size = 14, fill = "#5a5a66", align = "center", text = "{{ setting.contact }}" })

return {
  title = "Price sheet template",
  page = { w = 794, h = 1123 },
  settings = {
    { name = "brand", label = "Brand color", type = "color", value = "#4b2e83", group = "Branding" },
    { name = "company", label = "Company name", type = "text", value = "Your company", group = "Branding" },
    { name = "logo", label = "Logo", type = "image", value = "", group = "Branding" },
    { name = "font", label = "Headline font", type = "choice", options = { "sans", "serif", "mono" }, value = "sans", group = "Branding" },
    { name = "headline", label = "Headline", type = "text", value = "Plans that grow with you", group = "Words" },
    { name = "intro", label = "Introduction", type = "long", value = "Pick a plan today and change it whenever you like. **No setup fee**, and you can leave at the end of any month.", group = "Words" },
    { name = "contact", label = "Contact line", type = "text", value = "hello@example.com", group = "Words" },
    { name = "discount", label = "Discount, %", type = "number", value = 10, group = "Offer" },
  },
  components = {
    { name = "Plan", w = 214, h = 330,
      settings = {
        { name = "title", label = "Plan name", type = "text", value = "Plan" },
        { name = "price", label = "Price a month, €", type = "number", value = 29 },
        { name = "points", label = "What's included", type = "long", value = "- One thing\n- Another" },
        { name = "star", label = "Highlight this plan", type = "toggle", value = false },
      },
      nodes = {
        { kind = "rect", x = 0, y = 0, w = 214, h = 330, radius = 14, fill = "#ffffff", stroke = "#dcdce4", shadow = 14, bind = { stroke = "prop.star and setting.brand or '#dcdce4'", stroke_w = "prop.star and 3 or 1" } },
        { kind = "text", x = 20, y = 24, w = 174, size = 18, bold = true, fill = "#22222a", text = "{{ prop.title }}" },
        { kind = "text", x = 20, y = 56, w = 174, size = 38, bold = true, text = "{{ fmt(prop.price * (1 - setting.discount / 100)) }} €", bind = { fill = "setting.brand" } },
        { kind = "text", x = 20, y = 108, w = 174, size = 13, fill = "#77778a", text = "a month{{ setting.discount > 0 and ', was ' .. fmt(prop.price) .. ' €' or '' }}" },
        { kind = "line", x = 20, y = 144, w = 174, h = 0, stroke = "#dcdce4", stroke_w = 1, dash = 4 },
        { kind = "text", x = 20, y = 160, w = 174, size = 15, md = true, leading = 1.6, fill = "#444450", text = "{{ prop.points }}" },
      } },
  },
  nodes = n,
}
