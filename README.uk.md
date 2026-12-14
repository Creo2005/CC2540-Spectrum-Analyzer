# CC2540 Spectrum Analyzer & BLE Scanner

[English](README.md) · [Українська](README.uk.md)

[![CI](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/actions/workflows/ci.yml) [![v4.0.2 Pre-release](https://img.shields.io/badge/v4.0.2-Pre--release-orange)](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/tag/v4.0.2) ![Windows x64](https://img.shields.io/badge/Windows_10%2F11-x64-blue)

Перетворіть USB-донгл TI CC2540 на вимірювач рівня сигналу в діапазоні 2,4 ГГц і пасивний сканер Bluetooth Low Energy. Графік допоможе знайти завантажені частоти, а сканер покаже рекламні пакети пристроїв поблизу.

**[Завантажити повний пакет для Windows](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/download/v4.0.2/CC2540-Complete-v4.0.2-Windows-x64.zip)** · [Усі файли й контрольні суми](https://github.com/Creo2005/CC2540-Spectrum-Analyzer/releases/tag/v4.0.2)

Цільова платформа — Windows 10/11 x64. Інші системи не перевірялися. Попередня версія пройшла короткі апаратні тести. Тривалі випробування ще попереду. Для готового пакета не потрібні компілятори, Git або досвід програмування.

## Перше сканування

1. Розпакуйте повний ZIP в окрему папку. Спочатку прочитайте [інструкцію з фотографіями](docs/installation.uk.md).
2. Для першого встановлення на заводський донгл потрібен CC Debugger. Збережіть оригінальну прошивку перед стиранням. Якщо вже встановлено Combined 4.0.2, пропустіть програмування.
3. Підключіть прошитий донгл через USB, запустіть `cc2540-gui.exe`, виберіть його COM-порт і натисніть **START**. Перед переходом між спектром і BLE натисніть **STOP**. Радіомодуль працює лише в одному режимі одночасно.

![Spectrum Analyzer](docs/images/gui/spectrum.png)

| Вкладка | Можливості |
| --- | --- |
| Spectrum Analyzer | Порівнюйте RSSI на 40 частотах від 2402 до 2480 МГц із кроком 2 МГц. Переглядайте MIN, AVG, MAX, MAX HOLD і водоспад. Експортуйте PNG та CSV. |
| BLE Scanner | Приймайте класичні рекламні пакети BLE на каналах 37, 38 і 39. Фільтруйте записи, зберігайте назви, переглядайте історію та порівнюйте зміни RSSI. |
| Packet History | Переглядайте поля та байти пакетів. Експортуйте PCAP для Wireshark або CSV для таблиць. |
| Diagnostics | Порівнюйте лічильники каналів, помилки радіоприймача, передавання DMA та стан USB-черги. |

## Обладнання

| USB-донгл CC2540F256 | Підключення CC Debugger |
| --- | --- |
| ![CC2540 USB Dongle](docs/images/hardware/dongle.jpg) | ![CC Debugger, адаптер і донгл](docs/images/hardware/debugger.jpg) |

Для першого запису потрібен CC Debugger. Перед підключенням перевірте розпіновку та живлення за [покроковою інструкцією](docs/installation.uk.md). Після прошивання донгл працює самостійно через USB.

## Інтерфейс програми

### BLE Scanner

Пасивне приймання рекламних пакетів BLE, фільтрація пристроїв, перегляд RSSI та рекламних даних.

![BLE Scanner](docs/images/gui/scanner.png)

### Packet History

Перегляд декодованих полів і сирих байтів пакетів, експорт PCAP та CSV.

![Packet History](docs/images/gui/packet.png)

### Diagnostics

Лічильники приймача, каналів, DMA, USB та черг.

![Diagnostics](docs/images/gui/diagnostics.png)

Скриншоти BLE використовують синтетичні дані для захисту приватності; графіки спектра відтворюють записані вимірювання. Більше прикладів — у [посібнику користувача](docs/user-guide.uk.md).

## Документація

- [Обладнання, контакти, резервування, запис і усунення проблем](docs/installation.uk.md)
- [Ілюстрований посібник користувача](docs/user-guide.uk.md)
- [Посібник розробника та GitHub Actions](docs/building.uk.md)
- [Протокол USB](docs/protocol.md) · [Результати тестів](docs/validation.md) · [Історія змін](CHANGELOG.md)
- [Ліцензії та обмеження публікації](docs/licenses.md)

## Обмеження

RSSI показує відносну потужність прийнятого сигналу. За ним не можна надійно визначити відстань чи джерело. Позначки каналів орієнтовні. Сканер не відстежує з’єднання й не приймає аудіо Bluetooth Classic. Пристрій може припинити рекламу або змінити адресу. Підказки про тип, компанію й адресу не доводять особу пристрою. Збирайте лише дозволені дані та перевіряйте їх перед поширенням.

