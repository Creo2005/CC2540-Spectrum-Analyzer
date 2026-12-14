# Посібник розробника

[English](building.en.md) · [Українська](building.uk.md) · [USB](protocol.md) · [Перевірки](validation.md)

Для встановлення готового пакета скористайтеся [інструкцією](installation.uk.md).

## Локальні засоби

Потрібні Windows x64, PowerShell, Python 3.12+, Visual Studio C++ Build Tools із Windows SDK, Rust MSVC 1.100.1 і SDCC 4.6.0 із sdas8051, packihx та s51 у PATH. Запускайте з кореня проєкту. Перший запуск Cargo потребує мережі.

```powershell
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml --bin cc2540-gui
.\firmware\build_combined.ps1
python tools/check.py
.\firmware\test_combined.ps1
```

Скрипти прошивки використовують спільні об’єкти в build/combined402. Спочатку виконайте збірку. Симулятор перевіряє маркери 00 A5 та передає приклад потоку до Cargo. Застосунок зазвичай міститься в host/target/release/cc2540-gui.exe. Тести не програмують контролер.

## GitHub Actions

CI запускається на push, pull request та вручну на сервері Windows GitHub. Release збирає тег із коду з тими самими перевірками. Використовуйте vMAJOR.MINOR.PATCH відповідно до firmware/combined_mode.h. Ручний запуск вимагає наявного тегу на вибраному коміті. Перед новою версією оновіть залежні від номера скрипти й тести. Опубліковані файли не замінюються. Перед апаратним тестом перевірте SHA256SUMS.txt і Build-report.txt.

Частина USB-бібліотеки міститься в cc254x_sdcc_fork. Зміни протоколу синхронізуйте між firmware/combined_usb.c та host/src/protocol.rs. Для оновлення переліку залежностей виконайте cargo fetch --locked у host, потім python tools/notices.py --all з кореня.
