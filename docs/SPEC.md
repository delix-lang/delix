# Delix 1.0 — Language Specification

> این سند همان بخش‌های ۳ و ۴ فایل `PROJECT_STATE.md` است و مرجع رسمی زبان است. گرامر صوری در `GRAMMAR.md` آمده است.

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
- کلمه‌های رزرو: `and or not in is true false none me base when as of with`.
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


### قواعد دقیق Lexer (اضافه‌شده در M1، بدون تغییر در گرامر)
- **پایان دستور:** خط جدید. چند خط خالی پشت‌سرهم یک پایان دستور حساب می‌شوند. بعد از `[` و قبل از `]` ، `)` ، `}` پایان دستور ساخته نمی‌شود.
- **ادامهٔ خط:** اگر خط با یکی از این‌ها تمام شود، دستور در خط بعد ادامه دارد: `+ - * / % ** += -= *= /= == != < > <= >= <- -> => |> = , : ? ?? ?. . @ [` و `and or not in is`.
- **شروع با ادامه:** اگر خط بعد با `~ @ => |> . ?? ?. and or as` یا با `] ) }` شروع شود، به خط قبل می‌چسبد.
- داخل `( )` و `{ }` خط جدید نادیده گرفته می‌شود؛ داخل `[ ]` (بلوک) نه.
- **بیشینه‌خوانی:** `<-` همیشه یک نشانهٔ انتساب است؛ برای مقایسهٔ با عدد منفی بنویسید `$a < -1`.
- `[` بدون فاصله بعد از یک مقدار یعنی اندیس؛ با فاصله یعنی بلوک.
- نام‌ها می‌توانند حروف یونیکد، `_` و نیم‌فاصله (U+200C) داشته باشند؛ ارقام عدد فقط ASCII هستند.
- اعداد: `1_000` ، `0xFF` ، `0b1010` ، `1e3` ، `2.5` ، و با واحد `500ms 2s 50pct 90deg 12px`.
- رنگ‌ها: `#rgb` ، `#rgba` ، `#rrggbb` ، `#rrggbbaa`.
- رشته: فرار‌ها `\n \t \r \0 \\ \" \{ \} \u{XXXX}`؛ رشتهٔ چندخطی با `"""` و حذف تورفتگی مشترک.
- `///` توضیح مستندات است و توکن جداگانه دارد؛ `////` (چهار اسلش یا بیشتر) توضیح معمولی است.
