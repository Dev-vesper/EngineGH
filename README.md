# Engine

موتور بازی شخصی با Rust (wgpu + glam + hecs). همه‌چیز سورس همین ریپو است و قابل تغییر؛ بازی می‌تواند از لایه‌ی `engine_app` استفاده کند یا مستقیم به crateهای پایین‌تر وصل شود.

## ساختار

```
crates/   خود انجین (کتابخانه‌ها)
  engine_platform   پنجره، event loop، ورودی، حلقه‌ی گام ثابت (تنها crate وابسته به winit)
  engine_render     wgpu: سطح، MSAA، depth، پایپلاین، instancing
  engine_camera     دوربین fly (+ `screen_ray`)
  engine_raycast    ابزار ray casting (فقط glam): Ray، Aabb، تقاطع با مکعب، پرتو از پیکسل صفحه
  engine_time       FixedTimestep و SimControl (مکث / گام‌به‌گام / سرعت زمان)
  engine_tetve      کانتینر باینری `.tetve` (هدر، چانک، فهرست انتهایی، CRC، LZ4) — مستقل از ECS
  engine_scene      کامپوننت‌ها (Transform...)، اتصال ECS به رندر، ذخیره/بارگذاری صحنه روی `.tetve`
  engine_memory     `FrameArena` (حافظه‌ی گذرای هر فریم) و ردیاب heap
  engine_editor     ادیتور ImGui داخل برنامه (پنل‌ها)
  engine_app        لایه‌ی چارچوب: پنجره + رندر + ادیتور + ECS پشت trait ‏`Game`
tests/    تمام تست‌های واحد انجین (کریت `tests`؛ فقط از API عمومی استفاده می‌کند)
games/    بازی‌ها (هر پوشه یک برنامه)
  sandbox           بازی نمونه و الگوی بازی‌های جدید
apps/     ابزارها
  benchmark         بنچمارک انتها‌به‌انتها با خروجی JSON
  tetve             ابزار خط فرمان برای بازرسی فایل‌های `.tetve`
benchmarks/results/ گزارش‌های بنچمارک
```

وابستگی‌ها یک‌طرفه‌اند: `games` و `apps` ← `engine_app` ← بقیه. `engine_render` از winit خبر ندارد.

## ساخت بازی جدید

```bash
cp -r games/sandbox games/mygame
# در games/mygame/Cargo.toml مقدار name را به mygame تغییر دهید (workspace خودش پوشه را می‌شناسد)
cargo run -p mygame --release
```

بازی فقط `Game` را پیاده می‌کند:

| متد | کاربرد |
|---|---|
| `setup(&mut Engine)` | یک‌بار قبل از باز شدن پنجره: ساخت entityها، دوربین، محیط |
| `fixed_update(&mut Engine, dt)` | گیم‌پلی و فیزیک با نرخ ثابت (پیش‌فرض ۶۰Hz)؛ Transformها خودکار interpolate می‌شوند |
| `update(&mut Engine, &Input, dt)` | هر فریم: دوربین، ورودی، هرچه شبیه‌سازی نیست |

`Engine` شامل `world` (ECS)، `camera`، `env`، `sim` و `quit` است و همه‌ی فیلدها public هستند.
کامپوننت یک struct ساده است و سیستم یک تابع روی `World` (نمونه: `spin_system` در sandbox).

## حافظه‌ی گذرا (`Engine::frame`)

داده‌ای که فقط در همین فریم لازم است (رشته‌ی موقت، فهرست scratch) را به‌جای heap در `engine.frame` بگیرید؛ موتور آن را در شروع هر فریم reset می‌کند و ارجاعی از آن نباید از فریم بیرون بماند (borrow checker اجازه نمی‌دهد):

```rust
fn update(&mut self, engine: &mut Engine, _input: &Input, dt: f32) {
    let label = engine.frame.fmt(format_args!("dt = {dt:.4}"));   // بدون تخصیص heap در حالت پایدار
}
```

## ادیتور داخل بازی

وقتی بازی اجرا می‌شود ادیتور هم داخل همان برنامه است:

- **F1**: نمایش/پنهان‌کردن ادیتور
- **کلیک چپ روی یک شیء**: انتخاب (کلیک روی فضای خالی، انتخاب را پاک می‌کند)
- **نگه‌داشتن دکمه‌ی راست ماوس**: نگاه کردن (ماوس قفل می‌شود و UI آن را نمی‌بیند)؛ **Esc**: آزاد کردن ماوس (اگر آزاد بود، خروج)
- **منوی Engine**: «Open scene...» و «Save scene as...» دیالوگ انتخاب فایل را باز می‌کنند (مرورگر فایل ImGui داخل خود ادیتور؛ فیلتر `.tetve`، پسوند در ذخیره خودکار اضافه می‌شود و بازنویسی فایل موجود تأیید می‌خواهد). نام فایل فعلی در نوار منو دیده می‌شود.
- **F5 / F9**: ذخیره / بارگذاری مجدد صحنه‌ی فعلی (پیش‌فرض اولیه `GameConfig::scene_path` = `scenes/main.tetve`؛ بعد از Open یا Save as، همان فایل انتخاب‌شده)
- **WASD / Space / Ctrl / Shift**: حرکت دوربین

برای بازی‌هایی که می‌خواهند با کلیک چپ ماوس را قفل کنند: `GameConfig { grab_mode: GrabMode::ClickLeft, .. }`.
- منوی **View**: روشن/خاموش کردن پنل‌ها (Performance, Renderer, Memory, Simulation, Camera, Environment, Scene)

برای نسخه‌ی نهایی بدون ادیتور و بدون ردیاب حافظه:

```bash
cargo run -p mygame --release --no-default-features
```

## فرمت `.tetve` و ذخیره/بارگذاری صحنه

فایل‌های پروژه و صحنه باینری هستند (مشخصات کامل: `docs/TETVE.md`): هدر ۳۲ بایتی، چانک‌های تراز ۱۶ بایت، فهرست (TOC) و footer در انتها، CRC32 برای هر ساختار، فشرده‌سازی LZ4 برای هر چانک، و چانک‌های ناشناس اختیاری رد می‌شوند تا فایل‌های جدیدتر با ابزار قدیمی‌تر خوانده شوند. داده‌ی entityها ستونی و گروه‌بندی‌شده بر اساس مجموعه‌ی کامپوننت‌ها (مثل آرکتایپ) ذخیره می‌شود و بارگذاری هر جدول یک عملیات دسته‌ای است.

کامپوننت بازی با پیاده‌سازی `Persist` ذخیره‌پذیر می‌شود: یک «رکورد» `repr(C)` با اندازه‌ی ثابت و فیلدهای صریح (جدا از چیدمان حافظه).

```rust
struct Spin(f32);

impl Persist for Spin {
    const NAME: &'static str = "Spin";   // نام = هویت پایدار در فایل؛ بعداً عوضش نکنید
    type Record = f32;                    // هر نوع Pod با اندازه‌ی ثابت
    fn to_record(&self) -> f32 { self.0 }
    fn from_record(r: &f32) -> Self { Self(*r) }
}

fn setup(&mut self, engine: &mut Engine) {
    engine.registry.register::<Spin>();
}
```

- بارگذاری اتمیک است و همه‌ی offsetها و اندازه‌ها قبل از استفاده اعتبارسنجی می‌شوند؛ فایل خراب یا جعلی خطا می‌دهد، نه crash.
- اگر چیدمان یک کامپوننت در فایل با build فعلی فرق کند (اندازه یا `LAYOUT_VERSION`)، بارگذاری رد می‌شود، نه اینکه اشتباه خوانده شود.
- کامپوننت ناشناس در فایل رد و گزارش می‌شود.
- `PreviousTransform` ذخیره نمی‌شود و موقع بارگذاری ساخته می‌شود.
- ذخیره با فایل موقت و rename انجام می‌شود.
- بازرسی فایل: `cargo run -p tetve -- info scenes/main.tetve` (یا `verify`).

## بنچمارک

```bash
cargo run -p benchmark --release                       # ماتریس پیش‌فرض
cargo run -p benchmark --release -- --help
```

گزارش JSON در `benchmarks/results/` ذخیره می‌شود. اگر چند نتیجه روی نرخ نمایشگر قفل شدند، آن اجراها display-bound هستند؛ `--instances` بزرگ‌تر بدهید.

## تست

تست‌ها داخل فایل‌های سورس نیستند و همه در کریت `tests` هستند (ساختار پوشه‌ها آینه‌ی کریت‌هاست):

```bash
cargo test -p tests      # فقط تست‌ها
cargo test --workspace   # همه‌چیز
```

تست جدید = فایل جدید در `tests/src/<crate>/` و یک خط `mod` در `mod.rs` همان پوشه. چون تست‌ها بیرون از کریت‌اند، فقط API عمومی را می‌بینند؛ اگر چیزی برای تست لازم بود، آن را عمداً `pub` کنید.

## نیازمندی‌ها

Rust جدید (wgpu 30)، کامپایلر C++ (برای ImGui). روی دبیان: `build-essential`.

### ساخت روی ویندوز

هدف Rust فعال را با `rustc -Vv` بررسی کنید. اگر `host` برابر `x86_64-pc-windows-gnu` است، خطای `dlltool.exe: program not found` یعنی ابزارهای GNU ویندوز نصب نیستند یا در `PATH` قرار ندارند؛ این خطا از کد پروژه نیست.

یکی از این دو روش را انتخاب کنید:

- **MSVC (پیشنهادی):** Visual Studio یا Build Tools را با workload «Desktop development with C++» نصب کنید، سپس:
  ```powershell
  rustup toolchain install stable-x86_64-pc-windows-msvc
  cargo +stable-x86_64-pc-windows-msvc run -p sandbox --release
  ```
- **GNU فعلی:** در MSYS2 ترمینال MinGW 64-bit، `pacman -S --needed mingw-w64-x86_64-binutils` را اجرا کنید. سپس مسیر `C:\msys64\mingw64\bin` را به `PATH` ویندوز اضافه کرده و یک PowerShell جدید باز کنید. بررسی کنید `Get-Command dlltool.exe` ابزار را پیدا کند و دوباره `cargo run -p sandbox --release` را اجرا کنید.

## قواعد و تصمیم‌ها

- `docs/ENGINEERING.md`: قواعد مهندسی موتور (حافظه، `unsafe`، وابستگی، تست، فرمت داده)، مدل حافظه، اندازه‌گیری پایه و بدهی‌های شناخته‌شده.
- `docs/adr/`: رکورد تصمیم‌های معماری و وابستگی‌ها.
- `docs/TETVE.md`: مشخصات فرمت فایل.

## لایسنس

BSD 2-Clause (فایل `LICENSE`)؛ `license = "BSD-2-Clause"` در `[workspace.package]` تنظیم شده و همه‌ی crateها آن را به ارث می‌برند. هنگام توزیع باینری، اعلان‌های لایسنس وابستگی‌ها (بیشتر MIT/Apache-2.0) هم باید همراه آن بیاید.
