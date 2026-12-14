# CC2540 Spectrum Analyzer та BLE Scanner

[English](README.md) · [Протокол](docs/protocol.md) · [Перевірки](docs/validation.md) · [Версії](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases)

**Експериментальна прошивка 4.0.2 · Windows x64**

Один USB-донгл TI CC2540 вимірює рівні сигналу на частотах 2402–2480 МГц або пасивно приймає рекламні пакети BLE на каналах 37, 38 і 39. Радіомодуль спільний. Перед перемиканням натисніть **STOP**.

## Запуск

1. Якщо на пристрої вже є 4.0.2, повторний запис не потрібен. Перед першим записом збережіть повну резервну копію Flash. Запис [combined402.hex](dist/combined402.hex) стирає попередню програму. Для CC2540 використовуйте CC Debugger і перевірку запису SmartRF Flash Programmer.
2. Розпакуйте Windows-архів, запустіть `cc2540-gui.exe` і виберіть вільний COM-порт пристрою 1FFB:2200.
3. У **Spectrum Analyzer** доступні 40 точок із кроком 2 МГц, графік, водоспад, пікові значення, PNG та CSV. У **BLE Scanner** можна шукати за адресою, назвою, типом, компанією та UUID. Виберіть адресу, щоб відкрити деталі.
4. **Find Device** показує зміну RSSI відносно початкового рівня. **Known Devices** зберігає власні назви за адресою і її типом. **Packet History** дає змогу переглянути дані й експортувати PCAP або CSV. **Diagnostics** показує лічильники приймача та USB.

Сканер не перехоплює з’єднання. Після підключення пристрій може припинити рекламу. Приватні адреси змінюються, а власник Company ID чи MAC може відрізнятися від бренду. Дані Windows Bluetooth показуються окремо.

## Збірка з PowerShell

Потрібні Rust MSVC, засоби збірки Visual C++, Windows SDK, SDCC 4.6.0, sdas8051, packihx і s51. Виконайте з кореня проєкту.

```powershell
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml --bin cc2540-gui
.\firmware\build_combined.ps1
.\firmware\test_combined.ps1
```

Застосунок за замовчуванням потрапляє в `host/target/release/`, прошивка — у `build/combined402/`. Скрипти не записують пристрій. Для тестів потрібні результати попередньої збірки.

Це приватна версія для розробки. Перед поширенням перевірте умови використання сторонніх компонентів. [Джерела даних](host/assets/SOURCES.txt) · [Ліцензія Nordic](host/assets/Nordic-LICENSE.txt) · [USB-бібліотека](https://github.com/Creo2005/cc254x_sdcc).
