# PROJECT_STATE.md

## پروژه: زبان برنامه‌نویسی Delix

> این فایل **مرجع نهایی** پروژه است. مشخصات زبان در بخش «Delix 1.0» یک‌بار ثبت شده و جایگزین پیش‌نویس‌های 0.1 تا 0.3 است. از این به بعد فقط در پایان هر **مرحله (Milestone)** به‌روز می‌شود، نه در هر پیام.

---

## ۱. هویت پروژه
- **نام زبان:** Delix
- **پسوند فایل‌ها:** `.dlx`
- **متن‌باز:** روی GitHub، لایسنس MIT
- **هدف:** زبانی مستقل، قدرتمند و کامل، با قدرت منطقی C# (شیءگرایی، نوع‌ها، async، الگوی تطبیق، استثنا) و سادگی Python (لیست و نقشه، رشتهٔ درون‌یابی، آرگومان پیش‌فرض، ماژول، REPL) ولی با ظاهر و گرامر کاملاً اختصاصی.
- **ویژگی شاخص:** طراحی بصری (پنجره، عناصر، چیدمان، رویداد، انیمیشن) بخشی از خود زبان است، نه یک کتابخانهٔ جدا.
- **پلتفرم نسخهٔ اول:** Windows (بعداً Linux و macOS).

## ۲. تصمیم‌های قطعی
1. نام Delix و پسوند `.dlx`.
2. کد Delix هرگز به‌عنوان Python (یا هر زبان دیگر) اجرا نمی‌شود؛ مفسر/VM و گرافیک مال خود Delix است.
3. **زبان پیاده‌سازی: Rust** (توضیح در بخش ۷). Python و Lark در پروژه استفاده **نمی‌شوند**.
4. Parser دست‌نویس است (Lexer + Recursive Descent + Pratt)، نه ابزار آماده.
5. تایپ‌گذاری **تدریجی (Gradual)**: نوشتن نوع اختیاری است و اگر نوشته شود بررسی می‌شود؛ استنتاج نوع هم دارد.
6. هر نماد یک نقش ثابت دارد (جدول بخش ۳).
7. محیط طراحی Drag-and-drop در آینده، خروجی‌اش فایل `.dlx` است.

---

## ۳. Delix 1.0 — مشخصات زبان

### ۳.۱ نمادها (ثابت و نهایی)
| نماد | نقش |
|---|---|
| `!` | فرمان و کلمهٔ کلیدی (`!print`, `!task`, `!thing` ...) |
| `$` | نام متغیر و پارامتر |
| `*` | ساخت عنصر گرافیکی (فقط در ابتدای دستور؛ در وسط عبارت یعنی ضرب) |
| `[` `]` | بلوک. اگر `[` **بدون فاصله** بعد از یک مقدار بیاید یعنی اندیس (`$list[0]`) |
| `@` | جایگاه عنصر: `@ (x, y)` یا `@ center` |
| `~` | ویژگی ظاهری/سبکی: `~fill(#fff)` |
| `<-` | انتساب |
| `+=` `-=` `*=` `/=` | انتساب ترکیبی |
| `=>` | رویداد (`=> click [ ]`) و شاخهٔ الگو در `!match` |
| `?` | اول دستور: شرط. وسط عبارت: `شرط ? الف : ب` |
| `??` و `?.` | مقدار پیش‌فرض برای `none` / دسترسی امن |
| `->` | نوع بازگشتی و لامبدا |
| `\|>` | خط لوله (Pipe) |
| `..` و `..=` | بازه (بدون/با انتها): `1..5` و `1..=5` |
| `#` | رنگ: `#3978e8` |
| `{ }` | لیست `{1, 2}`، نقشه `{"a": 1}`، نقشهٔ خالی `{:}`، و درون‌یابی در رشته `"x = {$x}"` |
| `( )` | آرگومان، گروه‌بندی، `group` |
| `"…"` / `"""…"""` | رشته / رشتهٔ چندخطی |
| `//` ، `/* */` ، `///` | توضیح تک‌خطی، چندخطی، مستندات |
| `:` | نوع‌نویسی و جفت نقشه |
| `.` | دسترسی به عضو |

### ۳.۲ قواعد واژگانی
- فایل UTF-8؛ **نام‌ها می‌توانند فارسی/یونیکد باشند** (`$امتیاز <- 10`).
- هر خط یک دستور است؛ `;` لازم نیست. اگر خط با عملگر یا `,` تمام شود یا داخل `( )` باشد، ادامه دارد.
- خطی که با `~` یا `@` یا `=>` یا `as` شروع شود، ادامهٔ عنصر قبلی است.
- واحدها: `500ms` ، `2s` ، `50pct` ، `90deg` ، `12px` (px پیش‌فرض است).
- کلمه‌های رزرو: `and or not in is true false none me base when as of`.
- ماژول‌ها: `!use std.math` ، `!use "other.dlx"`.
- هر فایل حداکثر یک `!app` دارد؛ فایل کتابخانه `!app` ندارد.
- **`!run` حذف شد**: دستور `delix run file.dlx` برنامه را شروع می‌کند.

### ۳.۳ نوع‌ها
| نوع | معنی | نمونه |
|---|---|---|
| `count` | عدد صحیح ۶۴ بیتی | `13` |
| `decimal` | اعشاری ۶۴ بیتی | `3.14` |
| `word` | متن | `"Hello"` |
| `flag` | درست/نادرست | `true` |
| `shade` | رنگ | `#3978e8` |
| `group` | چندتایی ثابت (Tuple) | `(10, 20)` |
| `list<T>` | لیست | `{1, 2, 3}` |
| `map<K, V>` | نقشه | `{"a": 1}` |
| `none` | نبودن مقدار | `none` |
| `T?` | نوع اختیاری (می‌تواند `none` باشد) | `count?` |
| `any` | هر نوع (فقط وقتی لازم است) | |

- تبدیل نوع فقط صریح: `!to(word, $x)`؛ تنها استثنا `count` به `decimal` است.
- سرریز عدد صحیح خطای زمان اجراست (بی‌صدا دور نمی‌زند).

### ۳.۴ متغیر
```dlx
$score <- 100                 // متغیر قابل‌تغییر، نوع استنتاج می‌شود
$name: word <- "Delix"        // نوع صریح
!fixed $PI <- 3.14159         // ثابت
!live $n: count <- 0          // متغیر واکنشی (UI خودکار به‌روز می‌شود)
$score += 5
$best <- $maybe ?? 0          // اگر none بود 0
```
- دامنه: هر `[ ]` دامنهٔ خودش را دارد؛ داخل بلوک، متغیر بیرونی خوانده و تغییر داده می‌شود.
- نام تکراری در همان دامنه خطاست؛ در دامنهٔ درونی «سایه‌اندازی» مجاز است.

### ۳.۵ عملگرها
- ریاضی: `+ - * / % **` و تقسیم صحیح: `a div b`
- مقایسه: `== != > < >= <=` و `is` (بررسی نوع: `$x is word`) و `in` (`3 in $list`)
- منطقی: `and or not`
- خط لوله: `$list |> filter($x -> $x > 0) |> map($x -> $x * 2)`

### ۳.۶ جریان کنترل
```dlx
? ($score >= 100) [
    !print("win")
] ?elif ($score >= 50) [
    !print("ok")
] ?else [
    !print("try again")
]

$label <- ($score > 10) ? "high" : "low"

!repeat(3) [ !print("Delix") ]
!while($i < 10) [ $i += 1 ]
!each($x in 1..=5) [ !print($x) ]
!each($i, $v in $list) [ !print("{$i}: {$v}") ]    // اندیس و مقدار
!each($k, $v in $map) [ ... ]

!stop        // خروج از حلقه
!skip        // رفتن به دور بعد
```

### ۳.۷ الگوی تطبیق (`!match`)
```dlx
$text <- !match $n [
    0          => "zero"
    1..=9      => "small"
    $x when $x % 2 == 0 => "even"
    _          => "other"
]
```
- هر شاخه یک عبارت یا یک بلوک `[ ]` است. `_` یعنی «هر چیز دیگر». `when` شرط اضافه است.
- الگوها: مقدار، بازه، نوع (`word $w`)، ساختار (`Circle($r)`)، گروه (`($a, $b)`).
- اگر همهٔ حالت‌های یک `!choice` پوشش داده نشود، خطای زمان کامپایل است.

### ۳.۸ تابع
```dlx
!task add($a: count, $b: count = 0) -> count [
    !give $a + $b
]

$r <- add(2, 3)
$r <- add(b: 5, a: 1)         // آرگومان نام‌دار
!call add(1, 2)               // صورت صریح اختیاری (مثلاً برای مقدار تابعی)
$double <- $x -> $x * 2       // لامبدا
$sum <- ($a, $b) -> $a + $b
```
- تابع بدون `!give` مقدار `none` برمی‌گرداند.
- توابع مقدار هستند (می‌توان به متغیر داد یا آرگومان فرستاد).
- تعداد نامحدود آرگومان: `!task total(...$nums: count)`.
- تابع عمومی (Generic): `!task first<T>($items: list<T>) -> T?`.

### ۳.۹ شیءگرایی
```dlx
!rule Speaker [                           // اینترفیس
    !task speak() -> word
]

!thing Animal [                           // کلاس
    $name: word
    hidden $energy: count <- 10           // hidden = خصوصی
    shared $total: count <- 0             // shared = ایستا

    !init($name: word) [
        me.name <- $name
        Animal.total += 1
    ]
    !task eat() [ me.energy += 5 ]
    !task info -> word [ !give "{me.name} ({me.energy})" ]   // ویژگی محاسباتی (بدون پرانتز)
]

!thing Dog : Animal, Speaker [
    !init($name: word) [ base.init($name) ]
    over !task speak() -> word [ !give "Woof" ]
]

$d <- !new Dog("Rex")
!print($d.speak())
```
- `me` خود شیء، `base` کلاس والد.
- اعضا پیش‌فرض عمومی‌اند؛ `hidden` خصوصی، `shared` ایستا، `over` بازنویسی.
- **رکورد** (غیرقابل‌تغییر، مقایسهٔ ساختاری):
  ```dlx
  !record Point($x: decimal, $y: decimal)
  $p <- Point(1.0, 2.0)
  $q <- $p with (x: 5.0)          // نسخهٔ جدید
  ```
- **انتخاب** (Enum با داده — مثل Rust/C#):
  ```dlx
  !choice Shape [
      Circle($r: decimal)
      Rect($w: decimal, $h: decimal)
      Empty
  ]
  !task area($s: Shape) -> decimal [
      !give !match $s [
          Circle($r)     => 3.14159 * $r ** 2
          Rect($w, $h)   => $w * $h
          Empty          => 0
      ]
  ]
  ```

### ۳.۱۰ مجموعه‌ها
```dlx
$nums <- {5, 3, 8}
$nums.add(1)
$first <- $nums[0]
$last  <- $nums[-1]
$part  <- $nums[1..3]
$ages  <- {"Ali": 20, "Sara": 22}
$ages["Reza"] <- 30
$big <- $nums |> filter($n -> $n > 3) |> sort() |> map($n -> $n * 2)
```
متدهای استاندارد: `add remove insert clear len sort reverse map filter reduce first last any all sum min max find join keys values has slice`.

### ۳.۱۱ رشته
```dlx
$s <- "Score: {$score}, next: {$score + 1}"   // درون‌یابی
$multi <- """
    چندخطی
"""
```
- برای آکولاد واقعی: `\{`.
- متدها: `upper lower trim split replace starts ends has len slice format`.

### ۳.۱۲ مدیریت خطا
```dlx
!try [
    $data <- file.read("a.txt")
] !catch($e: FileError) [
    !print("Missing: {$e.message}")
] !catch($e: Error) [
    !print($e.message)
] !finally [
    !print("done")
]

!fail Error("something broke")        // پرتاب خطا
```
- خطاهای سفارشی: `!thing MyError : Error [ ... ]`.
- پیام خطا همیشه با نام فایل، خط و ستون و نمایش قطعهٔ کد است.

### ۳.۱۳ همزمانی (Async)
```dlx
async !task load($url: word) -> word [
    $r <- !wait http.get($url)
    !give $r.body
]

$text <- !wait load("https://example.com")

!spawn [ ... ]                 // اجرای همزمان یک بلوک
!after(500ms) [ ... ]          // یک‌بار بعد از تأخیر
!every(1s) [ ... ]             // تکرار دوره‌ای
```

### ۳.۱۴ ماژول و کتابخانهٔ استاندارد
- `!use std.math` سپس `math.sqrt(9)`.
- بسته‌ها: فایل `delix.toml` در ریشهٔ پروژه؛ دستور `delix add <package>`.
- ماژول‌های استاندارد: `std.core` (همیشه بارگذاری؛ شامل `!print !input !to !len !range !type`)، `std.math`، `std.text`، `std.time`، `std.random`، `std.file`، `std.json`، `std.http`، `std.os`، `std.ui`، `std.draw`، `std.audio`، `std.input`.

---

## ۴. گرافیک و رابط کاربری

### ۴.۱ ساختار برنامه
```dlx
!app("Hello Delix") [
    !window("Main") ~size(800, 500) ~fill(#202433) ~resizable(true) [
        *text("Hello World") @ (40, 40)
            ~font(32)
            ~ink(#ffffff)

        *rectangle @ (40, 110)
            ~size(220, 100)
            ~fill(#3978e8)
            ~round(12)
    ]
]
```
- اولین `!window` پنجرهٔ اصلی است. بقیه با `!open("Name")` و `!close("Name")`.
- ویژگی‌های پنجره: `~size ~fill ~title ~icon ~resizable ~fullscreen ~minsize`.

### ۴.۲ عناصر
`*text *rectangle *circle *line *image *button *input *check *slider *list *canvas`
و چیدمان: `*row *column *grid *stack *scroll`.

### ۴.۳ ویژگی‌ها (`~`)
`~size ~fill ~ink ~font ~round ~border ~shadow ~opacity ~visible ~gap ~pad ~margin ~align ~grow ~rotate ~scale ~cursor ~tip ~anim`

- جایگاه: `@ (40, 40)` مطلق، `@ center`، `@ (50pct, 20pct)`، `@ top-left`. داخل `*row` و `*column` نادیده گرفته می‌شود.
- نام‌دادن به عنصر و تغییر بعدی‌اش:
  ```dlx
  *text("0") as $label
  $label.text <- "5"
  $label~ink <- #ff0000
  ```

### ۴.۴ متغیر واکنشی (State)
```dlx
!live $n: count <- 0

*text("Count: {$n}")                  // خودکار به‌روز می‌شود
*button("+1") => click [ $n += 1 ]
```
هر `!live` که در رشته یا در `~prop` استفاده شود، با تغییر مقدار، همان بخش از رابط دوباره رسم می‌شود. نیازی به دستور رسم دستی نیست.

### ۴.۵ رویدادها
`=> click [ ]` ، `=> press` ، `=> release` ، `=> hover` ، `=> leave` ، `=> key("space")` ، `=> change` (برای `*input` و `*slider`) ، `=> focus` ، `=> scroll` ، `=> resize` ، `=> tick` (هر فریم) ، `=> start` ، `=> close`.

### ۴.۶ سبک و تم قابل‌استفادهٔ مجدد
```dlx
!style Card [
    ~fill(#2b3045)
    ~round(14)
    ~pad(16)
    ~shadow(0, 4, 12, #00000066)
]

*column ~use(Card) ~gap(8) [ ... ]

!theme Dark [
    $bg <- #202433
    $ink <- #ffffff
]
```

### ۴.۷ قطعهٔ قابل‌استفادهٔ مجدد (`!part`)
```dlx
!part Counter($start: count = 0) [
    !live $n <- $start
    *row ~gap(12) [
        *button("-") => click [ $n -= 1 ]
        *text("{$n}")
        *button("+") => click [ $n += 1 ]
    ]
]

// استفاده:
*Counter(5)
```

### ۴.۸ انیمیشن
```dlx
*circle ~size(40) ~fill(#e83939)
    ~anim(x, 0, 300, 800ms, ease)       // ویژگی، از، تا، مدت، منحنی
    ~anim(opacity, 1, 0, 2s, linear, loop)
```
منحنی‌ها: `linear ease in out bounce`. اختیاری: `loop` و `reverse`.

### ۴.۹ بوم رسم (`*canvas`)
```dlx
*canvas ~size(400, 300) => tick [
    draw.clear(#000000)
    draw.circle(200, 150, 30, #ffffff)
    draw.line(0, 0, 400, 300, #3978e8)
]
```

### ۴.۱۰ برنامهٔ کامل نمونه
```dlx
!app("Todo") [
    !live $items: list<word> <- {}
    !live $text: word <- ""

    !window("Main") ~size(420, 600) ~fill(#202433) [
        *column ~pad(20) ~gap(12) [
            *row ~gap(8) [
                *input as $box ~grow(1) ~tip("کار جدید")
                    => change [ $text <- $box.text ]
                *button("Add")
                    => click [
                        ? ($text.trim().len() > 0) [
                            $items.add($text)
                            $box.text <- ""
                            $text <- ""
                        ]
                    ]
            ]
            *list($items) ~gap(6)
        ]
    ]
]
```

---

## ۵. رفتار ابزار (CLI)
| دستور | کار |
|---|---|
| `delix new <name>` | ساخت پروژهٔ جدید |
| `delix run <file>` | اجرا |
| `delix check <file>` | بررسی نحو و نوع بدون اجرا |
| `delix fmt <file>` | قالب‌بندی استاندارد |
| `delix watch <file>` | اجرای مجدد خودکار با ذخیره (Hot reload) |
| `delix build <file>` | ساخت فایل `.exe` مستقل |
| `delix repl` | محیط تعاملی |
| `delix add <pkg>` | افزودن بسته |
| `delix doc` | تولید مستندات از `///` |

پیام خطا مثال:
```
error[E0012]: type mismatch
  --> main.dlx:12:18
   |
12 |     $score: count <- "ten"
   |                      ^^^^^ expected count, found word
```

---

## ۶. معماری
1. **Lexer:** تبدیل متن به توکن (با ردیابی فاصلهٔ قبل از `[` برای تشخیص اندیس/بلوک).
2. **Parser:** Recursive Descent برای دستورها و Pratt برای عبارت‌ها، با بازیابی از خطا (چند خطا در یک اجرا).
3. **AST:** درخت نحوی مستقل.
4. **تحلیل معنایی:** تفکیک نام‌ها، بررسی و استنتاج نوع، بررسی کامل‌بودن `!match`.
5. **تولید کد میانی (Bytecode):** مجموعه‌دستور مبتنی بر ثبات (Register-based).
6. **VM:** اجرای Bytecode، مدیریت حافظه (ابتدا شمارش مرجع `Rc`، بعداً GC ردیاب در صورت نیاز)، استثناها، Async با حلقهٔ رویداد.
7. **Graphics/UI Runtime:** درخت عناصر، موتور چیدمان (Flex-like)، سیستم واکنشی `!live`، رویدادها، انیمیشن.
8. **Standard Library:** به زبان Rust و (بخشی بعداً) به خود Delix.
9. **ابزار:** CLI، Formatter، Language Server (LSP) برای VS Code، نوارِ هایلایت (TextMate grammar)، و در آینده Delix Studio (طراحی بصری با پیش‌نمایش زنده).

---

## ۷. انتخاب زبان پیاده‌سازی: Rust
| گزینه | نتیجه |
|---|---|
| **Rust ✅** | سریع (نزدیک C)، ایمنی حافظه بدون GC، `enum` و Pattern Matching عالی برای AST و Bytecode، خروجی `.exe` مستقل بدون نیاز به نصب Runtime، ابزار عالی (`cargo`, `clippy`, `rustfmt`)، اکوسیستم رشد‌یافته برای گرافیک/پنجره، امکان نسخهٔ وب (WASM)، رایج در زبان‌های متن‌باز جدید |
| C# | ساخت UI ساده است ولی به .NET وابسته می‌شود و Runtime مستقل کامل نمی‌شود |
| C++ | سریع ولی خطای حافظه و ساخت/وابستگی دردسرساز |
| Go | ساده ولی GC و ضعف در نوع‌های جبری و گرافیک |
| Zig | هنوز ناپایدار |
| Python | کند، نیاز به نصب Python، با هدف استقلال زبان ناسازگار |

**کتابخانه‌های پیشنهادی (Rust):**
- `winit` (پنجره و رویداد)، `softbuffer` + `tiny-skia` (رسم دوبعدی نرم‌افزاری در ابتدا؛ بعداً `wgpu`)
- `cosmic-text` (متن و فونت، شامل **فارسی و راست‌به‌چپ**)
- `ariadne` یا `miette` (پیام خطای زیبا)
- `clap` (CLI)، `serde` + `toml` (پیکربندی)، `rodio` (صدا)، `insta` (تست Snapshot)

**ساختار ریپوی GitHub:**
```
delix/
├─ README.md
├─ LICENSE                 (MIT)
├─ PROJECT_STATE.md
├─ CONTRIBUTING.md
├─ docs/
│  ├─ SPEC.md              (همین مشخصات به‌صورت رسمی)
│  └─ GRAMMAR.md           (گرامر EBNF)
├─ crates/
│  ├─ delix-lexer/
│  ├─ delix-parser/
│  ├─ delix-ast/
│  ├─ delix-sema/
│  ├─ delix-vm/
│  ├─ delix-ui/
│  ├─ delix-std/
│  └─ delix-cli/
├─ examples/
├─ tests/
└─ editors/
   └─ vscode/
```

---

## ۸. نقشهٔ راه (Milestones)
| مرحله | هدف |
|---|---|
| M0 ✅ | ساخت ریپو، لایسنس، README، SPEC.md، گرامر EBNF |
| M1 ✅ | Lexer کامل با تست |
| M2 ✅ | Parser و AST برای کل زبان |
| M3 | مفسر هسته: متغیر، عملگر، شرط، حلقه، تابع، `!print` |
| M4 | تحلیل معنایی و سیستم نوع تدریجی |
| M5 | رشته، لیست، نقشه، بازه، لامبدا، Pipe، `!match` |
| M6 | `!thing` `!rule` `!record` `!choice` و خطاها |
| M7 | ماژول‌ها، `!use` و کتابخانهٔ استاندارد پایه |
| M8 | Bytecode و VM (جایگزین مفسر درخت‌محور) |
| M9 | پنجره و عناصر پایه (`text rectangle circle image button`) |
| M10 | چیدمان، رویدادها، `!live`، `!part`، `!style` |
| M11 | انیمیشن، `*canvas`، صدا، `async` |
| M12 | CLI کامل (`fmt check watch build repl`) |
| M13 | افزونهٔ VS Code و LSP |
| M14 | نسخهٔ 1.0 عمومی |
| M15 | Delix Studio (طراحی بصری Drag-and-drop) |

---

## ۹. وضعیت پیشرفت
- [x] نام Delix و پسوند `.dlx`
- [x] هدف استقلال از Python
- [x] نمادگذاری اختصاصی (`! $ * [ ] @ ~ <- =>  ?`)
- [x] سبک ویژگی‌های گرافیکی (`~fill ~ink ~font ~round`)
- [x] مشخصات کامل زبان Delix 1.0 (این فایل)
- [x] انتخاب زبان پیاده‌سازی: Rust
- [x] طرح معماری، ریپو و نقشهٔ راه
- [x] **M0:** ساختار ریپو (workspace با `cargo`)، `README.md`، `LICENSE` (MIT)، `CONTRIBUTING.md`، CI، `docs/SPEC.md`، `docs/GRAMMAR.md`، پوشهٔ `examples/`
- [x] **M1:** Lexer کامل (`crates/delix-lexer`) با ۲۵ تست و تست خودکار روی همهٔ نمونه‌ها؛ دستور `delix lex file.dlx`؛ بدون وابستگی خارجی
- [x] **M2:** AST (`crates/delix-ast`) و Parser (`crates/delix-parser`، Recursive Descent + Pratt) با بازیابی از خطا؛ ۳۹ تست؛ همهٔ نمونه‌های `examples/` بدون خطا پارس می‌شوند؛ دستورهای `delix check` و `delix parse`
- [ ] **M3:** مفسر هسته (متغیر، عملگر، شرط، حلقه، تابع، `!print`)
- [ ] M4 به بعد (جدول بخش ۸)

## ۱۰. نکته‌های باز (فقط جزئیات کوچک)
- نام سازمان/ریپوی GitHub و لوگو.
- نام نهایی فرمان `delix` برای CLI (اگر با ابزار دیگری تداخل داشت).
- جزئیات منحنی‌های انیمیشن و فهرست کامل ویژگی‌های `~`: در M10 تکمیل می‌شود بدون تغییر در گرامر.

## ۱۱. قدم بعدی
**M3:** مفسر هسته روی AST: مقدارها و نوع‌های پایه، متغیر و دامنه، عملگرها، `?`/`?elif`/`?else`، `!repeat`/`!while`/`!each`، `!task`/`!give`، `!print`، و گزارش خطای زمان اجرا با خط و ستون. دستور `delix run file.dlx`.

## ۱۲. قانون به‌روزرسانی (اصلاح‌شده)
- مشخصات بخش ۳ و ۴ **قفل‌اند**؛ تغییر آن‌ها فقط با درخواست صریح کاربر و با افزایش شمارهٔ نسخه (مثلاً 1.1) انجام می‌شود.
- این فایل فقط در **پایان هر Milestone** (یا بعد از تصمیم مهم) به‌روز می‌شود و نسخهٔ جدید به‌صورت فایل ارائه می‌شود، نه در هر پیام.

## ۱۳. گزارش M0 و M1 (آخرین به‌روزرسانی)
- کلمهٔ `with` به فهرست کلمه‌های رزرو اضافه شد (در مثال رکورد استفاده شده بود ولی در فهرست نبود؛ اصلاح باگ مشخصات، نه تغییر زبان).
- قواعد دقیق خط جدید و ادامهٔ خط در انتهای `docs/SPEC.md` ثبت شد (پایان دستور، ادامهٔ خط، اندیس در برابر بلوک، بیشینه‌خوانی `<-`).
- نیم‌فاصله (U+200C) در نام‌ها مجاز است تا نام فارسی مثل `$می‌خواهم` درست کار کند.
- ساختار فعلی ریپو: `crates/delix-lexer`، `crates/delix-cli`، `docs/`، `examples/`، `.github/workflows/ci.yml`. بقیهٔ crateها با رسیدن مرحله‌شان ساخته می‌شوند.
- ابزار: `cargo fmt`، `cargo clippy -D warnings` و `cargo test` همه بدون خطا.

## ۱۴. گزارش M2 (آخرین به‌روزرسانی)
- AST: هر گره Span دارد؛ `$x <- v` همیشه `Assign` است و تصمیم «تعریف یا به‌روزرسانی» با مرحلهٔ معنایی (M4) است؛ `VarDecl` فقط برای `!fixed`، `!live` و تعریف نوع‌دار.
- `(e)` همان `e` است و `(a, b)` یک `Group` (چندتایی) است.
- فراخوانی `f(x)` و اندیس `$a[0]` فقط وقتی `(` یا `[` بدون فاصله بعد از مقدار بیاید؛ با فاصله، `[` شروع بلوک است (مثلاً `!match $s [`). `$a [0]` خطای نحوی است.
- `?elif` و `?else` باید سر هم نوشته شوند (`?` بدون فاصله قبل از `elif`/`else`)؛ می‌توانند روی خط بعد از `]` هم بیایند.
- `$a <-` در انتهای خط ادامهٔ خط حساب می‌شود (پس `$a <-\n 5` درست است).
- بازیابی از خطا: چند خطا در یک اجرا گزارش می‌شود و بقیهٔ کد پارس می‌شود؛ خطاهای داخل `{}` رشته‌ها با موقعیت دقیق گزارش می‌شوند.
- ابزار: `cargo fmt`، `cargo clippy -D warnings` و `cargo test` (۲۵ تست Lexer + ۳۹ تست Parser + تست مثال‌ها) همه سبزند.
