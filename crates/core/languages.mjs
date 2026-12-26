// Writes the languages in languages.json that stand after the first twenty:
// names, numbers and dates from the Unicode data that Node carries (CLDR).
// The few words of our own, and the forms for numbers, are written here.
//   node crates/core/languages.mjs
// Then compare all of them: see examples/langs.mjs.
import { readFileSync, writeFileSync } from 'node:fs';
const FILE = new URL('./languages.json', import.meta.url), BY_HAND = 20;
const TWO = 'n == 1 and 1 or 2', LOW = 'n >= 0 and n <= 1 and 1 or 2', SLAVIC = 'n % 1 ~= 0 and 3 or n % 10 == 1 and n % 100 ~= 11 and 1 or n % 10 > 1 and n % 10 < 5 and (n % 100 < 12 or n % 100 > 14) and 2 or 3';
// all | total | none | more | goal | other | scan
const OURS = {
  ro: ['Toate|Total|Niciun rând potrivit|Alte rânduri: {}|Obiectiv|Altele|Scanați pentru a deschide', 'n == 1 and 1 or (n % 1 ~= 0 or n == 0 or n % 100 > 0 and n % 100 < 20) and 2 or 3'],
  el: ['Όλα|Σύνολο|Δεν βρέθηκαν γραμμές|Ακόμη γραμμές: {}|Στόχος|Άλλα|Σαρώστε για άνοιγμα', TWO],
  hu: ['Összes|Összesen|Nincs megfelelő sor|További sorok: {}|Cél|Egyéb|Olvassa be a megnyitáshoz', TWO],
  sk: ['Všetky|Spolu|Žiadne vyhovujúce riadky|Ďalšie riadky: {}|Cieľ|Ostatné|Naskenujte a otvorte', 'n == 1 and 1 or n % 1 ~= 0 and 3 or n > 1 and n < 5 and 2 or 4'],
  sl: ['Vse|Skupaj|Ni ustreznih vrstic|Še vrstic: {}|Cilj|Drugo|Skenirajte za odpiranje', 'n % 1 ~= 0 and 3 or n % 100 == 1 and 1 or n % 100 == 2 and 2 or (n % 100 == 3 or n % 100 == 4) and 3 or 4'],
  hr: ['Sve|Ukupno|Nema odgovarajućih redaka|Još redaka: {}|Cilj|Ostalo|Skenirajte za otvaranje', SLAVIC],
  sr: ['Све|Укупно|Нема одговарајућих редова|Још редова: {}|Циљ|Остало|Скенирајте за отварање', SLAVIC],
  bg: ['Всички|Общо|Няма подходящи редове|Още редове: {}|Цел|Други|Сканирайте, за да отворите', TWO],
  mk: ['Сите|Вкупно|Нема соодветни редови|Уште редови: {}|Цел|Други|Скенирајте за отворање', 'n % 1 == 0 and n % 10 == 1 and n % 100 ~= 11 and 1 or 2'],
  be: ['Усе|Усяго|Няма адпаведных радкоў|Яшчэ радкоў: {}|Мэта|Іншае|Скануйце, каб адкрыць', 'n % 1 ~= 0 and 4 or n % 10 == 1 and n % 100 ~= 11 and 1 or n % 10 > 1 and n % 10 < 5 and (n % 100 < 12 or n % 100 > 14) and 2 or 3'],
  tr: ['Tümü|Toplam|Uygun satır yok|{} satır daha|Hedef|Diğer|Açmak için tarayın', TWO],
  az: ['Hamısı|Cəmi|Uyğun sətir yoxdur|Daha {} sətir|Hədəf|Digər|Açmaq üçün skan edin', TWO],
  kk: ['Барлығы|Жиыны|Сәйкес жол жоқ|Тағы {} жол|Мақсат|Басқа|Ашу үшін сканерлеңіз', TWO],
  is: ['Allt|Samtals|Engar línur passa|Fleiri línur: {}|Markmið|Annað|Skannaðu til að opna', 'n % 1 == 0 and n % 10 == 1 and n % 100 ~= 11 and 1 or 2'],
  he: ['הכול|סך הכול|אין שורות מתאימות|עוד שורות: {}|יעד|אחר|סרקו כדי לפתוח', '(n == 1 or n > 0 and n < 1) and 1 or n == 2 and 2 or 3'],
  ar: ['الكل|المجموع|لا توجد صفوف مطابقة|صفوف أخرى: {}|الهدف|أخرى|امسح للفتح', 'n == 0 and 1 or n == 1 and 2 or n == 2 and 3 or n % 1 ~= 0 and 6 or n % 100 > 2 and n % 100 < 11 and 4 or n % 100 > 10 and 5 or 6'],
  fa: ['همه|جمع|ردیف مناسبی نیست|{} ردیف دیگر|هدف|سایر|برای باز کردن اسکن کنید', LOW],
  ur: ['سب|کل|کوئی مماثل قطار نہیں|مزید قطاریں: {}|ہدف|دیگر|کھولنے کے لیے اسکین کریں', TWO],
  hi: ['सभी|कुल|कोई मेल खाती पंक्ति नहीं|और पंक्तियाँ: {}|लक्ष्य|अन्य|खोलने के लिए स्कैन करें', LOW],
  mr: ['सर्व|एकूण|जुळणारी ओळ नाही|आणखी ओळी: {}|उद्दिष्ट|इतर|उघडण्यासाठी स्कॅन करा', TWO],
  ne: ['सबै|जम्मा|मिल्ने पङ्क्ति छैन|थप पङ्क्तिहरू: {}|लक्ष्य|अन्य|खोल्न स्क्यान गर्नुहोस्', TWO],
  gu: ['બધા|કુલ|મેળ ખાતી પંક્તિ નથી|વધુ પંક્તિઓ: {}|લક્ષ્ય|અન્ય|ખોલવા માટે સ્કેન કરો', LOW],
  pa: ['ਸਾਰੇ|ਕੁੱਲ|ਕੋਈ ਮੇਲ ਖਾਂਦੀ ਕਤਾਰ ਨਹੀਂ|ਹੋਰ ਕਤਾਰਾਂ: {}|ਟੀਚਾ|ਹੋਰ|ਖੋਲ੍ਹਣ ਲਈ ਸਕੈਨ ਕਰੋ', '(n == 0 or n == 1) and 1 or 2'],
  te: ['అన్నీ|మొత్తం|సరిపోలే వరుసలు లేవు|మరిన్ని వరుసలు: {}|లక్ష్యం|ఇతరాలు|తెరవడానికి స్కాన్ చేయండి', TWO],
  kn: ['ಎಲ್ಲಾ|ಒಟ್ಟು|ಹೊಂದುವ ಸಾಲುಗಳಿಲ್ಲ|ಇನ್ನಷ್ಟು ಸಾಲುಗಳು: {}|ಗುರಿ|ಇತರೆ|ತೆರೆಯಲು ಸ್ಕ್ಯಾನ್ ಮಾಡಿ', LOW],
  ml: ['എല്ലാം|ആകെ|യോജിക്കുന്ന വരികളില്ല|കൂടുതൽ വരികൾ: {}|ലക്ഷ്യം|മറ്റുള്ളവ|തുറക്കാൻ സ്കാൻ ചെയ്യുക', TWO],
  bn: ['সব|মোট|মেলে এমন কোনো সারি নেই|আরও সারি: {}|লক্ষ্য|অন্যান্য|খুলতে স্ক্যান করুন', LOW],
  ta: ['அனைத்தும்|மொத்தம்|பொருந்தும் வரிசைகள் இல்லை|மேலும் வரிசைகள்: {}|இலக்கு|மற்றவை|திறக்க ஸ்கேன் செய்யவும்', TWO],
  th: ['ทั้งหมด|รวม|ไม่มีแถวที่ตรงกัน|อีก {} แถว|เป้าหมาย|อื่นๆ|สแกนเพื่อเปิด', '1'],
  vi: ['Tất cả|Tổng|Không có hàng phù hợp|Còn {} hàng|Mục tiêu|Khác|Quét để mở', '1'],
  id: ['Semua|Total|Tidak ada baris yang cocok|{} baris lagi|Target|Lainnya|Pindai untuk membuka', '1'],
  ms: ['Semua|Jumlah|Tiada baris yang sepadan|{} baris lagi|Sasaran|Lain-lain|Imbas untuk membuka', '1'],
  ja: ['すべて|合計|該当する行はありません|ほか{}行|目標|その他|読み取って開く', '1'],
  zh: ['全部|合计|没有符合的行|还有 {} 行|目标|其他|扫码打开', '1'],
  'zh-TW': ['全部|合計|沒有符合的列|還有 {} 列|目標|其他|掃描開啟', '1'],
  ko: ['전체|합계|일치하는 행이 없습니다|{}개 행 더 있음|목표|기타|스캔하여 열기', '1'],
  ca: ['Tots|Total|No hi ha cap fila que coincideixi|Més files: {}|Objectiu|Altres|Escanegeu per obrir', TWO],
  eu: ['Guztiak|Guztira|Ez dago bat datorren errenkadarik|Errenkada gehiago: {}|Helburua|Besteak|Eskaneatu irekitzeko', TWO],
  gl: ['Todos|Total|Non hai filas que coincidan|Máis filas: {}|Obxectivo|Outros|Escanea para abrir', TWO],
  sq: ['Të gjitha|Gjithsej|Nuk ka rreshta që përputhen|Rreshta të tjerë: {}|Synimi|Të tjera|Skanoni për ta hapur', TWO],
  hy: ['Բոլորը|Ընդամենը|Համապատասխան տողեր չկան|Եվս տողեր՝ {}|Նպատակ|Այլ|Սկանավորեք բացելու համար', 'n >= 0 and n < 2 and 1 or 2'],
  ka: ['ყველა|სულ|შესაბამისი სტრიქონი არ არის|კიდევ სტრიქონები: {}|მიზანი|სხვა|გასახსნელად დაასკანირეთ', TWO],
};
// Calendars and numerals that reports are read in. Arabic has the numerals of Europe here, as in most business papers.
export const local = c => c + (c === 'ar' ? '-u-ca-gregory-nu-latn' : '-u-ca-gregory');
const bare = s => s.replace(/[\u200e\u200f\u061c]/g, '');
// Letters beyond a to z. Those that are letters of their own in the alphabet are found by Unicode's order.
const LETTERS = { ro: 'ăâîșşțţ', hu: 'áéíóöőúüű', sk: 'áäčďéíľĺňóôŕšťúýž', sl: 'čšž', hr: 'čćđšž', tr: 'çğıöşü', az: 'çəğıöşü', is: 'áðéíóúýþæö', vi: 'ăâđêôơư', ca: 'ç', sq: 'çë', eu: 'ñ', gl: 'ñ' };
const ROOT = { đ: 'd', ð: 'd', ı: 'h', æ: 'z', þ: 'z', ə: 'e' };
function make(code) {
  const id = local(code), day = t => new Date(Date.UTC(2026, t, 4)), f = (o, d) => new Intl.DateTimeFormat(id, { ...o, timeZone: 'UTC' }).formatToParts(d).map(p => ({ ...p, value: bare(p.value) }));
  const digits = new Intl.NumberFormat(id, { useGrouping: false }).format(9876543210).split('').reverse().join(''), own = digits !== '0123456789';
  const plain = s => own ? s.replace(/./gu, c => digits.includes(c) ? '' + digits.indexOf(c) : c) : s;
  const pattern = (o, named) => f(o, day(2)).map(p => ({ day: () => plain(p.value).length > 1 ? 'DD' : 'D', month: () => /^\d/.test(plain(p.value)) ? plain(p.value).replace(/\d+/, d => d.length > 1 ? 'MM' : 'M') : named, year: () => 'YYYY', literal: () => p.value, era: () => p.value }[p.type]?.() ?? '')).join('').trim();
  const twelve = g => Array.from({ length: 12 }, (_, m) => g(m)), part = (o, m) => f(o, day(m)).find(p => p.type === 'month').value;
  const list = a => a.some(s => /\s/.test(s)) ? a : a.join(' ');
  const long = pattern({ dateStyle: 'long' }, 'MMMM'), alone = twelve(m => { const s = part({ year: 'numeric', month: 'long' }, m); return /^[^\p{L}]+$/u.test(s) ? f({ month: 'long' }, day(m)).map(p => p.value).join('') : s; }), beside = twelve(m => part({ dateStyle: 'long' }, m)), week = w => Array.from({ length: 7 }, (_, k) => bare(new Intl.DateTimeFormat(id, { weekday: w, timeZone: 'UTC' }).format(new Date(Date.UTC(2026, 11, 21 + k)))));
  const n = new Intl.NumberFormat(id).formatToParts(1234567.8), of = t => bare(n.find(p => p.type === t)?.value ?? '');
  const money = new Intl.NumberFormat(id, { style: 'currency', currency: 'EUR', currencyDisplay: 'narrowSymbol' }).formatToParts(-1234.5).map(p => ({ minusSign: '{-}', currency: '{sign}', literal: bare(p.value), integer: '{n}' }[p.type] ?? '')).join('').trim().replace(/(\{n\})+/g, '{n}').replace('{-}{n}', '{n}');
  // Where a word for a size begins, and how large it is.
  const units = [];
  for (let p = 3; p < 13; p++) {
    const s = new Intl.NumberFormat(id, { notation: 'compact', maximumFractionDigits: 1, useGrouping: false }).formatToParts(2.5 * 10 ** p), v = +plain(s.map(x => x.type === 'decimal' ? '.' : /integer|fraction/.test(x.type) ? x.value : '').join('')), at = s.findIndex(x => x.type === 'compact');
    if (at < 0) continue;
    const word = bare((s[at - 1]?.type === 'literal' ? s[at - 1].value : '') + s[at].value).replaceAll(' ', '\u00a0');
    const by = Math.round(2.5 * 10 ** p / v);
    if (units.at(-1)?.[0] !== by) units.push([by, word, 1]); else if (units.at(-1)[2]++ === 1) units.at(-1)[1] = word;
  }
  const usual = units.length >= 3 && [1e3, 1e6, 1e9].every((b, i) => units[i][0] === b), base = new Intl.Collator(id, { sensitivity: 'base' }).compare, root = c => base(c, 'z') > 0 ? 'z' : ROOT[c] ?? c.normalize('NFD')[0];
  const letters = [...LETTERS[code] ?? ''].filter(c => { const r = root(c); return base(r, c) < 0 && (r === 'z' || base(c, String.fromCharCode(r.charCodeAt(0) + 1)) < 0); }).sort(base).map(c => root(c) + c);
  const [words, plural] = OURS[code], w = words.split('|');
  const name = new Intl.DisplayNames([code], { type: 'language' }).of(code);
  return { code, name: name[0].toLocaleUpperCase(code) + name.slice(1), decimal: of('decimal'), group: of('group'),
    ...(n.filter(p => p.type === 'integer')[1].value.length === 2 ? { group_rest: 2 } : {}), ...(own ? { digits } : {}),
    months: list(alone), ...(alone.join() !== beside.join() && !/^\d/.test(beside[0]) ? { months_with_day: list(beside) } : {}), months_short: list(twelve(m => { const s = part({ month: 'short', day: 'numeric' }, m); return /^\d+$/.test(s) ? alone[m] : s; })), weekdays: list(week('long')), weekdays_short: list(week('short')),
    long, short: pattern({ year: 'numeric', month: '2-digit', day: '2-digit' }, 'MMM'), month: pattern({ year: 'numeric', month: 'long' }, 'MMMM'),
    ...(usual ? { thousand: units[0][1], million: units[1][1], billion: units[2][1] } : { units: units.map(([b, s]) => `${b}:${s}`) }), money, plural, ...(letters.length ? { letters: letters.join(' ') } : {}),
    words: { all: w[0], total: w[1], none: w[2], more: w[3], goal: w[4], other: w[5], scan: w[6] } };
}
if (process.argv[1] === new URL(import.meta.url).pathname) {
  const head = readFileSync(FILE, 'utf8').split('\n  },\n  {\n').slice(0, BY_HAND).join('\n  },\n  {\n').replace(/\n  \}\n?\]?\s*$/, '');
  const show = l => '  {\n' + Object.entries(l).map(([k, v]) => `    ${JSON.stringify(k)}: ${JSON.stringify(v).replace(/[\u00a0\u202f\u2009]/g, c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'))}`).join(',\n') + '\n  }';
  writeFileSync(FILE, head + '\n  },\n' + Object.keys(OURS).map(c => show(make(c))).join(',\n') + '\n]\n');
  console.log(JSON.parse(readFileSync(FILE, 'utf8')).length, 'languages');
}
