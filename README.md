# IO Arena — เกม .io ออฟไลน์หลายเกมในแอพเดียว (Rust 100%)

![version](https://img.shields.io/badge/version-0.1.0-blue) ![rust](https://img.shields.io/badge/Rust-100%25-orange) ![offline](https://img.shields.io/badge/offline-100%25-brightgreen)

แอปเกมแนว **.io** แบบออฟไลน์ เขียนด้วย **Rust แบบเต็มรูปแบบ** — ตัวเกมทั้งหมด (เอนจินเรนเดอร์, UI, AI บอท, 4 เกม) อยู่ในภาษา Rust ล้วน ไม่ใช้เกมเอนจินสำเร็จรูป โชว์เมนู Hub สวย ๆ เลือกสกิน/ชื่อผู้เล่น เล่นได้ทั้งบน **Android (APK)** และ **Desktop (Windows/Linux/macOS)**

> ดาวน์โหลด APK ได้จากหน้า **Releases** ของ repo นี้ (ไฟล์ `io-arena-v0.1.0.apk`) — ติดตั้งได้เลย ไม่ต้องมีเน็ต ไม่ต้องสมัครอะไร

## เกมที่มีในเวอร์ชัน 0.1.0

| เกม | แนว | วิธีเล่น |
|---|---|---|
| **Snake Arena** | slither.io | กินออร์บให้ยาวที่สุด บูสต์ (Space/ปุ่มขวา) อย่าชนลำตัวงูตัวอื่น เก็บออร์บจากงูที่ตาย |
| **Blob Arena** | agar.io | กินเพลเล็ตและบล็อบที่เล็กกว่า หลีกไวรัสสีเขียว กด Eject คายมวล |
| **Paper Turf** | paper.io | ออกนอกอาณาเขต ลากเทรล แล้วกลับบ้านเพื่อยึดพื้นที่ ถ้าเทรลโดนตัด = แพ้ |
| **Bullet Arena** | shooter .io | ยิงบอท เก็บไอเทม (+HP / Rapid / Shield) ทำคิลให้ติดอันดับ 1 |

ทุกเกมมีบอท AI หลายตัว มีตารางผู้นำ (Leaderboard), Minimap, หน้าจอ Game Over, เก็บคะแนนสูงสุด (Best Score) ลงเครื่องอัตโนมัติ

## ตัวละครสไปรท์หลายเฟรม (แอนิเมชัน)

วาดและสร้างเฟรมแอนิเมชันด้วยสคริปต์ `tools/gen_sprites.py` (Pillow):

- **ฮีโร่** — เดิน 4 เฟรม × 3 ทิศ (ลง/ขึ้น/ข้าง กดพลิกซ้าย-ขวา) กระพริบตา แกว่งแขนขา
- **หุ่นยนต์บอท** — 4 เฟรม × 3 ทิศ มีไฟที่หน้าอกและกระบังตาเรืองแสง
- **สไลม์** — 4 เฟรม (ปกติ / กระพริบตา / กำลังกิน / ดีใจสุด ๆ)
- **หัวงู** — 3 เฟรม (ปากปิด / อ้าปากตอนบูสต์ / แลบลิ้น)
- **แมวสัตว์เลี้ยง** — เดินตามในหน้า Hub 4 เฟรม หางกระดิก

ดูภาพรวมเฟรมทั้งหมดได้ที่ `assets/sprites/preview_all.png` — สไปรท์ถูกแปลงเป็นข้อมูล RGBA ฝังในเกมโดยตรง (`src/sprites_data.rs`) แก้ไข/สร้างใหม่ได้ด้วยคำสั่งเดียว:

```bash
python3 tools/gen_sprites.py   # ต้องลง Pillow: pip install pillow
```

## วิธีเล่น

### บนมือถือ (Android)
- **นิ้วซ้าย** = จอยสติ๊กเคลื่อนที่ · **นิ้วขวา** = เล็ง/ยิง, บูสต์, Eject แล้วแต่เกม
- แตะชื่อในหน้า Hub เพื่อสุ่มชื่อ · ปุ่ม Back = หยุดเกม/ย้อนกลับ

### บนคอมพิวเตอร์ (Desktop)
- **WASD / ลูกศร** = เคลื่อนที่ · **เมาส์** = เล็ง/บูสต์ · **Space** = แอ็กชัน · **ESC/P** = หยุดเกม
- หน้า Hub: คลิกที่ชื่อแล้วพิมพ์ชื่อได้เลย · กด `1-4` เลือกเกมเร็ว · คลิกวงสีเลือกสกิน

## Build เอง

ต้องการ Rust toolchain (`rustup`) — ส่วน Android APK ง่ายสุดคือให้ GitHub Actions ใน repo นี้ build ให้ (ทุกครั้งที่ tag `v*` หรือpublish Release)

### Desktop
```bash
cargo run --release                       # เปิดเกมเวอร์ชันเดสก์ท็อป
cargo run -- --screenshot shots           # เรนเดอร์ภาพทุกเกมแบบ headless (ใช้เทสใน CI)
cargo test --lib                          # รัน unit tests
```

### Android (APK) — โลคอล
```bash
# 1) ติดตั้ง Android SDK + NDK 26, Rust targets และ cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/26.3.11394342   # ปรับ path ให้ตรงเครื่อง

# 2) Build Rust เป็น .so ยัดลงโปรเจกต์ Android
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs \
  build --release --no-default-features --features android

# 3) Build APK (ไฟล์จะอยู่ที่ android/app/build/outputs/apk/debug/app-debug.apk)
cd android && ./gradlew assembleDebug
```

### Android (APK) — ผ่าน GitHub Actions (วิธีที่ใช้รีลีส 0.1.0)
Repo นี้มี workflow `.github/workflows/build-apk.yml` อยู่แล้ว: รันเทส Rust → เรนเดอร์ screenshots → cross-compile `.so` → `gradle assembleDebug` → แนบไฟล์ `io-arena-v0.1.0.apk` เข้า Release โดยอัตโนมัติเมื่อ publish release / push tag `v*` (กด Re-run แบบ manual ได้จากแท็บ Actions)

## โครงสร้างโปรเจกต์

```
src/
  engine.rs        # ซอฟต์แวร์เรนเดอร์ (framebuffer), ฟอนต์ bitmap, อินพุต, UI helpers
  font.rs          # ฟอนต์ 5x7
  sprites_data.rs  # สไปรท์แอนิเมชัน (สร้างอัตโนมัติจาก tools/gen_sprites.py)
  games/
    hub.rs         # เมนูหลัก: ชื่อผู้เล่น, เลือกสีสกิน, การ์ดเกม, ฮีโร่+แมวเดินแอนิเมชัน
    snake.rs       # Snake Arena
    agar.rs        # Blob Arena
    paper.rs       # Paper Turf
    shooter.rs     # Bullet Arena
  app.rs           # สเตทเครื่อง (Hub/เล่น/หยุด/เกมโอเวอร์), แปลงสัมผัสเป็น twin-stick
  save.rs          # เซฟชื่อ/สี/คะแนนสูงสุดลงไฟล์ในเครื่อง (ออฟไลน์ 100%)
  main.rs          # หน้าต่างเดสก์ท็อป (minifb) + โหมด screenshot สำหรับ CI
  android.rs       # JNI bridge ไปยังฝั่ง Android
android/           # โปรเจกต์ Android: Kotlin เป็นเปลือกบาง ๆ (View + สัมผัส + frame loop)
                   # ตัวเกมทั้งหมดอยู่ใน Rust; Kotlin เรียก nativeFrame() ทุกเฟรม
assets/sprites/    # ภาพสไปรท์แบบ PNG (ดู/แก้ได้) ประกอบด้วย preview_all.png
tools/gen_sprites.py
.github/workflows/build-apk.yml
```

สถาปัตยกรรม: Rust เรนเดอร์ลง framebuffer (`Vec<u32>` ARGB) ของตัวเองทั้งหมด ไม่พึ่ง GPU — เอนจินเดียวกันขับทั้งหน้าต่างเดสก์ท็อปและ Bitmap ของ Android ผ่าน JNI จึงอัปเดตเกมได้จากที่เดียว

## Roadmap (หลัง 0.1)
- เสียงเอฟเฟกต์แบบสังเคราะห์ (WebAudio ไม่มี — ใช้ beep engine ใน Rust)
- โหมดผู้เล่น 2 คนบนเครื่องเดียวกัน (คีย์บอร์ดคู่)
- เกมที่ 5: `.io` แนววิ่งหนีซอมบี้ / แนวรถชน
- สกินตัวละครเพิ่ม (ปลดล็อกตามคะแนนสูงสุด)

## License
MIT
