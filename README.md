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
  engine_scene      کامپوننت‌ها (Transform...) و سیستم‌های اتصال ECS به رندر
  engine_memory     ردیاب heap
  engine_editor     ادیتور ImGui داخل برنامه (پنل‌ها)
  engine_app        لایه‌ی چارچوب: پنجره + رندر + ادیتور + ECS پشت trait ‏`Game`
tests/    تمام تست‌های واحد انجین (کریت `tests`؛ فقط از API عمومی استفاده می‌کند)
games/    بازی‌ها (هر پوشه یک برنامه)
  sandbox           بازی نمونه و الگوی بازی‌های جدید
apps/     ابزارها
  benchmark         بنچمارک انتها‌به‌انتها با خروجی JSON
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

## ادیتور داخل بازی

وقتی بازی اجرا می‌شود ادیتور هم داخل همان برنامه است:

- **F1**: نمایش/پنهان‌کردن ادیتور
- **کلیک چپ روی یک شیء**: انتخاب (کلیک روی فضای خالی، انتخاب را پاک می‌کند)
- **نگه‌داشتن دکمه‌ی راست ماوس**: نگاه کردن (ماوس قفل می‌شود و UI آن را نمی‌بیند)؛ **Esc**: آزاد کردن ماوس (اگر آزاد بود، خروج)
- **WASD / Space / Ctrl / Shift**: حرکت دوربین

برای بازی‌هایی که می‌خواهند با کلیک چپ ماوس را قفل کنند: `GameConfig { grab_mode: GrabMode::ClickLeft, .. }`.
- منوی **View**: روشن/خاموش کردن پنل‌ها (Performance, Renderer, Memory, Simulation, Camera, Environment, Scene)

برای نسخه‌ی نهایی بدون ادیتور و بدون ردیاب حافظه:

```bash
cargo run -p mygame --release --no-default-features
```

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
