page{ size = "A4", margin = 56, columns = 2, numbers = true, gap = 9 }
theme{ font = "serif", size = 12.5 }
local J = function(s) return text(s, { align = "justify" }) end
heading("How rivers remember their floods", { wide = true, size = 24 })
text("Ona Upytė, *Institute of Water*   Jonas Krantas, *School of Maps*", { wide = true })
J([[**Abstract.** We measure how long the bed of a river keeps the traces of a flood, and find that the time grows with the square root of its depth, as in ]] .. ref("root") .. [[. Older work ]] .. cite("upe", "krantas") .. [[ had found no such law.]])
heading("Introduction", { level = 2, id = "intro" })
for i = 1, 3 do J([[Rivers shift their beds after every flood^[A flood here is any day whose flow is five times the yearly mean.], and the sand they leave behind keeps a layered record. Reading that record requires patience, a steel tube, and somebody willing to stand in cold water for several hours. In ]] .. ref("methods") .. [[ we describe a quicker way, whose results ]] .. ref("growth") .. [[ shows.]]) end
heading("Methods", { level = 2, id = "methods" })
J([[Let $h$ be the depth and $T$ the time. For grains of size $d$ we expect]])
formula([[T = \alpha\,\sqrt{\frac{h}{g\,d}}\left(1+\beta\ln\frac{h}{h_0}\right)]], { id = "root" })
J([[where $\alpha$ and $\beta$ are found by fitting. The program is short:]])
code([[
def fit(h, t):
    # least squares, in logs
    a = polyfit(log(h), log(t), 1)
    return exp(a[1]), a[0]
]], { lang = "python" })
data("g", "depth,time\n1,2.1\n2,3.0\n4,4.2\n8,5.9\n16,8.4\n")
figure{ chart{ "g", x = "depth", y = "time", type = "line", h = 180 }, caption = "Time against depth, in years and metres.", id = "growth" }
for i = 1, 5 do J([[Every measurement was repeated thrice, and the median kept. Where the three disagreed by more than a tenth, the place was visited again in the following week, and the older numbers were thrown away without regret^[All of them are kept in the archive of the institute.].]]) end
figure{ table{ "g" }, caption = "The numbers.", id = "numbers" }
heading("What it means", { level = 2 })
for i = 1, 6 do J([[The law in ]] .. ref("root") .. [[ holds from one metre to sixteen. ]] .. ref("numbers") .. [[ gives the numbers, and they agree with those of the older study ]] .. cite("krantas") .. [[ wherever both exist, which surprised us, because its authors worked by hand.]]) end
quote("A river never forgets, it only takes its time.", "A ferryman at Rusnė")
sources{ upe = "O. Upytė. *Sand and time.* Water Letters 12, 2024.", krantas = "J. Krantas. *Maps of moving beds.* 2019." }
