# Lite Browser (`lite-browser`)

متصفح خفيف الرام لنظام ويندوز مبني بلغة **Rust** فوق **WebView2** (`wry` + `tao`).

## البنية (الخطوة 0)

- `src/main.rs`: نقطة الدخول وحلقة الأحداث (`tao::event_loop`).
- `src/app.rs`: إنشاء شريط الواجهة العلوي (`chrome_view`) وإدارة الـ `WebView` لكل تبويب.
- `src/tab.rs`: تعريف `Tab` و `TabState { Live }`.
- `src/tab_manager.rs`: إدارة قائمة التبويبات المفتوحة والمغلقة مؤخراً.
- `src/ipc.rs`: رسائل JSON بين الواجهة/الصفحات وRust، وتحويل مدخلات شريط العنوان لرابط أو بحث.
- `ui/`: واجهة HTML/CSS/JS محلية خفيفة بدون أي framework (الوضع الفاتح والداكن، تقلّص التبويبات، والاختصارات).
- `docs/measurements.md`: جدول قياسات استهلاك الرام الفعلي.

## البناء والتشغيل

```bash
cargo build
cargo run
```
