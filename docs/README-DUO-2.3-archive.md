# DUO 2.3 RU для VODKA

Независимая модификация [Vice Link 0.17.1 от NextMP](https://git.gtahub.st/NextMP/ViceLink/releases), 14 декабря 2026 года. Для установки открывайте ПРОЧТИ-МЕНЯ.txt. В игру копируется только папка mods. Папки с кодом и примерами экранов предназначены для просмотра.

Based on GotTwoApples by TideOPL and contributors: https://github.com/TideOPL/GotTwoApples

## Что изменено

В 2.3 RU разделы не переставляются при подключении. F11 и Ctrl+F2 вызывают одно меню. При повторном открытии сохраняются страница, строка и положение в списке. Подключение, комната, выбор режима, голос, профиль, задания, напарники и общий мир собраны в разделе «Онлайн». Действия над своим персонажем и читы доступны в «Обычной игре». Транспорт, телепорт и интерфейс можно настроить из главного меню. В «Настройках» находятся клавиши, перемещение окна, запись параметров и сведения о программе.

При обновлении с DUO 2.0–2.2 сохраните копии файлов, закройте игру и замените только mods/ViceLink.dll на обоих ПК. При первой установке скопируйте папку mods. Не публикуйте архив и настройки. В них есть общий пароль. Никаких дополнительных мод-меню для DUO ставить не нужно.

## Как работают новые функции

- В «Сюжет вдвоём» включены механизмы ожидания и согласования сцен. «Свободная игра» отключает их и сохраняет обмен состоянием мира. Оба режима рассчитаны на ведущего и одного гостя. Смена режима требует перезапуска комнаты.
- В «Тест с ботом» встроенный сервер принимает только локальные подключения. Второй клиент проходит сетевое подключение и получает состояние ведущего. Он передаёт координаты, готовность и события посадки, может следовать, ждать, идти к метке, отправлять метку по запросу и реагировать на чат. Бот имитирует перемещение, включая пассажирское место. Он не строит маршрут вокруг препятствий, не общается голосом и не выполняет сюжетные задачи.
- Ники и значки напарников на карте настраиваются отдельно от общих меток. Командная точка с коротким звуком живёт 20 секунд, одна на игрока. В радиусе 40, 80 или 120 м появляется подпись с расстоянием. Сервер проверяет режим, координаты и частоту отправки. Отправитель определяется соединением. Поддерживаются личные точки навигации и команда отправить свою позицию по Ctrl+P.
- Предпросмотр запрашивается после задержки 550 мс при выборе модели в каталоге. Временная машина заморожена, полупрозрачна и лишена столкновений. Перед удалением проверяются идентификатор, модель и места в машине. Поздние ответы от движка обрабатываются отдельно от подтверждённого спавна. Предпросмотр рассчитан на открытую ровную площадку в свободной игре.
- Однопользовательские эффекты по умолчанию отключены. Параметры бессмертия, автолечения, защиты надетой брони, неуязвимости машины и автозаправки сохраняются. При подключении к сети применение этих эффектов прекращается.
- Действующие настройки хранятся в mods/ViceLink/DUO.ini. При первом запуске используются значения mp.ini. Для обновления сначала записывается временный файл. «Сохранить сейчас» доступно и при отключённой автоматической записи. Данные сетевого персонажа сохраняются отдельно в player_profile.ini. Динамические события, состояние сессии, активные задания и выбранная строка не переносятся между запусками игры.

В качестве примеров интерфейса использованы [M0](https://github.com/AntiDajjal/m0-mod-menu), [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) и [VImenu](https://vgtimes.ru/games/gta-6/files/101849-vimenu-v1-1-0-odinochnoe-mod-menju-i.html). Для DUO подготовлены собственные обработчики выбора, предпросмотра, сетевых меток и хранения параметров. Отдельные плагины из примеров не устанавливаются. В исходной базе Vice Link уже использованы части игрового кода Menyoo DX12 от joeplenty. Сведения об авторстве и лицензия MIT сохранены в NOTICE.md и LICENSES/MIT-menyoo-dx12.txt.

## Интерфейс и прежние функции

Переведены интерфейс, подсказки, быстрые фразы, основные уведомления сервера и подписи спидометра. Для крупных надписей добавлены русские буквы. Названия программ, имена игроков, названия игровых моделей, служебные команды, текст лицензий, исходные материалы и часть системных ошибок сохраняют свой исходный язык. Для кириллицы увеличен атлас шрифта, добавлено отображение русских букв в резервном растровом шрифте. Окно меню по умолчанию справа, индикатор скорости внизу справа. Во время настройки прибора окно переходит на противоположную сторону. Тестовые изображения в папке «Примеры» получены тем же кодом раскладки с программной отрисовкой и тестовым фоном. Шрифт Segoe UI и масштаб в игре могут выглядеть иначе.

- Масштаб меню от 80% до 140% регулируется в «Интерфейсе» или клавишами PgUp и PgDn, а также плюсом и минусом. Ctrl+0 возвращает 100%. Компактный режим скрывает пояснения под заголовками плиток.
- Отдельная настройка «Дальность обзора» регулирует приближение внутри обычной рамки мини-карты. F3 при закрытом меню переключает четыре расстояния и автоматический режим. Клавишу можно отключить. Для проекта использована сигнатура SET_RADAR_ZOOM_TO_DISTANCE из [руководства VISE для камеры и интерфейса](https://github.com/letilav0/VISE/blob/main/docs/re-deep/cam-hud-streaming-1.0.2.1.md).
- Отступы и угол из версии 2.2 сохраняются. Для версий 2.0 и 2.1 используется новая точка привязки справа внизу. У прибора четыре размера, выбор угла и 13 вариантов отступов по каждой оси. Доступны счётчик пути и рекорд скорости. Дополнительные значки показывают наличие и активность нитро, долю заполнения бака и состояние двигателя. Неизвестные значения отмечаются прочерком. В режиме «ДЕМО» используются тестовые показания.
- «Телепорт» включает метку с карты, возврат, пять локальных точек и отключённое по умолчанию сочетание Ctrl+End. При переходе к метке мод запрашивает загрузку местности и проверяет поверхность. При тайм-ауте он пытается вернуть объект в исходное место. Сохранённые точки используют записанную высоту.
- «Транспорт» включает 194 позиции в девяти категориях, избранную модель и выбор дистанции. За рулём доступны ремонт, пополнение топлива и установленного нитро, остановка и выравнивание машины. Игровые команды этих двух разделов запускаются локально в свободной игре. Они не рассылаются другим клиентам и не управляют персонажем друга.
- Показания спидометра берутся из скорости местной машины. Когда за рулём нет игрока, индикатор скрывается. В сетевой игре повторно используются данные модуля транспорта. Вне сессии проверка идёт с интервалом не менее 40 мс.
- Ведущий управляет общими настройками. При подключении гость получает последнее переданное состояние времени и погоды, параметры DUO и доступные сведения о текущем задании. Сверка по умолчанию идёт каждые три секунды и дополнительно при изменении правил. Кнопка повторной отправки обновляет эти данные. Параметры плотности действуют на появление машин и прохожих в свободной игре.
- Параметры роликов, действий на заданиях и групповых решений применяются в коде существующего кооператива. При известных номерах миссий меню сравнивает их. Готовность каждого игрока передаётся напарнику. Автоматического переноса сохранений между ПК нет.
- Параметры интерфейса и вида персонажа остаются локальными. В DUO.ini строка duo_v2 содержит параметры трейнера в формате JSON. Общий пароль этой пары записан в параметрах password и join_password. При подготовке логов оба поля скрываются.
- Файл rvas.json и клиент туннеля взяты без изменений из полного релиза NextMP. Для новых функций добавлены вызовы из профиля игры 1.0.2.1 в mp/src/drive.rs. Эту сборку не следует использовать с другим профилем. Игра и VODKA не распространяются. Не устанавливайте одновременно другие версии Vice Link.

При подборе функций и сверке каталога использованы [Kerosene](https://github.com/ACDevkit/Kerosene), его [документация](https://kerosene.gg/docs/) и [GTA6Master для VODKA](https://github.com/dliedke/gta6master-vodka). Для данных автомобиля и команд карты использованы [профиль и примеры VISE](https://github.com/letilav0/VISE). Условия MIT приведены в LICENSES/MIT-Kerosene.txt и LICENSES/MIT-VISE.txt. Модели и другие файлы игры в архив не включены. Для этих настроек не требуется устанавливать их или загружать их код. Подробности исходной сетевой реализации есть в [описании кооператива](https://git.gtahub.st/NextMP/ViceLink/src/branch/main/docs/COOP.md) и в docs/COOP.md внутри исходников.

## Проверки и ограничения

| Проверка | Результат |
| --- | --- |
| Сборка DLL под Windows x64 | Успешна, формат PE32+, экспорт DllMain |
| Сетевой протокол | 31 успешная проверка |
| Сервер | 90 успешных проверок |
| Интерфейс | 39 успешных проверок |
| Страницы, настройки и действия DUO | 26 успешных проверок |
| Вызов транспорта | 7 успешных проверок |
| Игровые вызовы с имитацией движка | 10 успешных проверок |
| Бот, обмен по UDP и файл параметров | 5 успешных проверок |

Всего 208 успешных запусков автоматических проверок. В отдельном наборе повторно используются некоторые тесты интерфейса. Пропущенные и отфильтрованные тесты в сумму не входят. Для проверки тренировочного режима запущены два клиента и сервер на локальном UDP-адресе. Клиент ведущего получил корректное состояние бота и метку, отправленную по запросу. Также проверены чтение старого файла настроек, запись и повторная загрузка нового, сохранение выбора после F11, отсутствие повторяющихся команд DUO на проверяемых страницах и отображение кириллицы на разрешениях от 800×600 до 3840×2160.

В drive_offline.rs используется имитация игровых вызовов. Она проверяет ограничения на миссии и в пассажирском кресле, отмену неудачного перехода, обнуление защиты при подключении, снятие временной модели после закрытия, запоздалый ответ движка и сохранность подтверждённого транспорта. Реакцию движка на эти команды нужно подтвердить в игре.

Для Windows скомпилирован тестовый модуль клиента. Его запуск в этой среде недоступен. VODKA 0.7.1, отрисовка, приближение мини-карты и показания в игре, вызов моделей, телепортация, команды обслуживания, туннель Cloudflare и прохождение миссий на двух физических ПК не проверялись. Частичная синхронизация двух экземпляров игры не гарантирует совпадения телефонных разговоров, каждого прохожего, транспорта, контрольной точки и прогресса. Поддержка версии 1.0.2.1 зависит от совместимости игрового окружения с Vice Link. Делайте резервные копии.

## Исходный код и сборка для разработчиков

Source.zip содержит изменённое дерево исходного кода, включая Cargo.lock. В его корне файл DUO-CHANGES.txt перечисляет изменения относительно архива ViceLink-v0.17.1-source.zip. Исходная документация NextMP оставлена для справки.

Сборка проверена кросс-компилятором Rust 1.100.1 с MinGW-w64. Для пересборки из корня исходного дерева нужен Rust с целевой платформой x86_64-pc-windows-gnu, подходящий компоновщик MinGW-w64 и зависимости из Cargo.lock. Обычная установка готового мода не требует этих инструментов.

```sh
cargo build --locked --release --target x86_64-pc-windows-gnu -p vicelink-mp
cargo test --locked -p vicelink-mp-proto -p vicelink-mp-server -p vicelink-mp-ui --lib -- --test-threads=1
cargo test --locked -p vicelink-mp --test duo_offline -- --test-threads=1
cargo test --locked -p vicelink-game --lib vehicle::spawn:: -- --test-threads=1
cargo test --locked -p vicelink-mp --test drive_offline -- drive_adapter:: --test-threads=1
cargo test --locked -p vicelink-mp --test practice -- practice_live practice_preferences companion::tests preference_file::tests --test-threads=1
```

Библиотека после сборки находится в target/x86_64-pc-windows-gnu/release/ViceLink.dll.

Контрольная сумма SHA-256 файла mods/ViceLink.dll из комплекта 2.3 RU находится в SHA256SUMS.txt. Чтобы проверить свою установку, откройте PowerShell в папке с vodka.exe и выполните команду ниже. Она только читает файл.

```powershell
Get-FileHash -LiteralPath .\mods\ViceLink.dll -Algorithm SHA256
```

## Авторы и лицензии

Базовая версия Vice Link разработана NextMP. Список авторов и условия использования приведены в AUTHORS.md, LICENSE, LICENSE-ATTRIBUTION.md, NOTICE.md и каталоге LICENSES. Изменения DUO распространяются на условиях GPL-3.0-or-later с сохранением уведомлений исходного проекта. Программа поставляется без гарантий.

В комплекте находится неизменённый cloudflared.exe от Cloudflare, Inc. под Apache-2.0. Он используется для подключения по ссылке. Базовые файлы проверены по [опубликованным контрольным суммам](https://git.gtahub.st/NextMP/ViceLink/releases) версии 0.17.1.

```text
7e266aeb7def9d5d6d67f777728bf251f7280e5f9531fa466a41cce0ac409867  ViceLink-v0.17.1-FULL.zip
451a644b10c6515244b8c37ea11655586e903c6e5318ef1318afb8419ed4ff61  ViceLink-v0.17.1-source.zip
```

Новая DLL скомпилирована из изменённых исходников и не подписана. Контрольные суммы файлов именно этой сборки перечислены в SHA256SUMS.txt. Не передавайте архив с общим паролем третьим лицам.


---

## Upstream README for reference

<p align="center"><img src="docs/brand/vice-link-banner.png" alt="Vice Link" width="100%"></p>

<h1 align="center">Vice Link</h1>

<p align="center">
  <img alt="version" src="https://img.shields.io/badge/version-0.17.1-ff78aa">
  <img alt="loaders" src="https://img.shields.io/badge/runs%20on-LarpCity%20%7C%20VODKA-8a5cff">
  <img alt="status" src="https://img.shields.io/badge/status-beta%20(testing)-ffd26e">
  <img alt="license" src="https://img.shields.io/badge/license-GPL--3.0--or--later-lightgrey">
</p>

**Vice Link is an open-source multiplayer mod that runs on LarpCity and VODKA.**
Play together with friends: shared world, cars, chat, voice, PvP and 1v1 duels, and now the story in **Co-op** (experimental), on your own server or through a private link.

> **Works with:** **LarpCity** and **VODKA** (both used in real sessions).
> **Status:** beta. Features new in 0.5.0 to 0.17.1 are **still being tested**, and **Co-op is experimental**; see [Status](#status). **Want to help?** See [TESTING.md](TESTING.md) .

> **Disclaimer**
> - Unofficial fan project. **Not** affiliated with, endorsed by or associated with Rockstar Games or Take-Two Interactive.
> - This repository **contains no game files, game assets or copyrighted game disassembly**. You **must own the game**.
> - Don't use it to harm, harass or grief other players.

---

## Contents

| | |
|---|---|
| [Install](#install) | First install and updates |
| [Controls](#controls) | Keys and controller |
| [Features](#features) | What the mod does |
| [Co-op (Experimental)](#-co-op-story-mode-experimental) | Play the story together |
| [Status](#status) | What works, what is in testing, known issues |
| [Roadmap](#roadmap) | Where Vice Link is going, on the way to 1.0 |
| [Hosting](#hosting) | In game, dedicated server, server list |
| [Reporting bugs](#reporting-bugs) | How to help us test, and which logs to send |
| [Building from source](#building-from-source) | Rust toolchain, tests |
| [Credits & license](#credits--license) | |

---

## Install

Download from **[Releases](https://git.gtahub.st/NextMP/ViceLink/releases)**. Pick **one** zip:

| File | For |
|---|---|
| `ViceLink-v0.17.1-FULL.zip` | **First install.** Everything, including the official `cloudflared.exe` for hosting through a link. |
| `ViceLink-v0.17.1-UPDATE.zip` | **Update from an earlier Vice Link.** Keeps your settings, friends and character. |
| `SHA256SUMS.txt` | Checksums to confirm your download is the original, unmodified file. |
| `ViceLink-v0.17.1-source.zip` | The source code of this release. |

### First install (game closed)

1. Unpack the whole FULL zip (right-click, **Extract All**).
2. Double-click **`Install-ViceLink.cmd`** in the unpacked folder. It finds LarpCity or VODKA by itself, puts every file in the right place, and checks what the mod needs (the right game version, the Visual C++ runtime, files blocked by Windows).
3. Start the game and press **F11** (controller: **RB + D-pad Right**).

**Not working?** Play once, close the game, then run `Install-ViceLink.cmd check`: it reads the game's logs and tells you what went wrong.

**By hand** (instead of step 2): copy the `mods` folder from the zip into your launcher folder. For **LarpCity** that's the folder that has `bin\` in it (not `bin\` itself); for **VODKA**, the folder that has `vodka.exe` in it.

### Update (game closed)

1. Unpack the UPDATE zip and double-click **`Install-ViceLink.cmd`** (or copy its `mods` folder over your launcher folder, replacing the files).
2. Start the game. Your settings, friends and character stay as they were.

> **Everyone in a session should run the same version.**

### Check your download

```powershell
Get-FileHash .\ViceLink-v0.17.1-FULL.zip   # compare with SHA256SUMS.txt
```

---

## Controls

| Action | Keyboard | Controller |
|---|---|---|
| Menu (Server Browser, Host, Join, Players, Settings, Profile) | `F11` | `RB + D-pad Right` |
| Chat | `]` | — |
| Scoreboard (hold) | `~` | — |
| Voice (hold, or Open Mic in Settings) | `N` | — |
| Aimed player's page (1v1, teleport, friend) | `G` | — |
| Accept / decline a 1v1 | `Y` / `X` | — |
| Pick up a weapon another player dropped | `E` | — |

Every key can be changed in **Settings**.

---

## Features

### 🌴 Vice City, together
Drive, fly, sail or just walk the streets with your friends. Everyone sees the same cars, outfits, weather, time of day and even the same radio station. Want quieter streets? One switch clears the traffic: random cars are stopped where the game makes them, while police, ambulances, trains, shop staff and gangs stay.

When you host, join or leave, the camera rises into the sky like the game's own character switch, the world is made ready up there, and it comes back down.

### 🧍 Be anyone
Pick your own character from about 1,400 people in the game and keep your look. Jason and Lucia are always kept safe.

### 🔫 Fight
- **Free-for-all PvP** with every weapon in the game, plus a kill feed. Hits show blood and reactions, and one hit never takes more than 40% of your health, so fights stay fair.
- **1v1 duels:** aim at a player, press `G`, and challenge them. A 3-2-1 countdown, a private arena, a live score, and a big VICTORY at the end. The host picks the kills, the time and the arena size.

### 💰 Your money and weapons, saved
Every server keeps your **cash, bank and weapons**. They come back each time you join, and you keep them when you die. Pay friends with `/pay`, and server admins can give or take money and weapons. Drop a weapon and the others see its name above it on the ground: the first to press `E` next to it gets it, and it can never be duplicated.

### 🎙️ Talk
Chat, private messages, and **voice chat in stereo**: you hear your friends from where they stand.

### 🌐 Play your way
- Find games in the in-game **Server Browser**, or host your own and share a link. Your IP stays private.
- Add friends with a code like `Name#1234`, and jump to them with `/tp`, car and passengers included.
- See the same people on the street as your friends (on by default since 0.13.0).
- Smooth movement: other players are shown about 100–150 ms behind, and the server sends far players less often so busy servers stay smooth.
- A clean, modern look: rounded glass menus, a status panel at the top (ping, players, host, session clock), and server cards with version, region, ping and signal.
- Server updates are announced: a banner with the reason counts down for everyone, and you rejoin by yourself after the restart.
- Real game icons for weapons, the menu and the kill feed, built by the mod from your own game files the first time it starts.

### 🤝 Co-op story mode (Experimental)
Play the GTA VI story together: one player is **Jason**, one is **Lucia**, and up to 4 friends join them (6 players at most). Early in the story (chapter 1) there is only Jason: one player is Jason and the others help with their own characters. Tick **Co-op** on the Host page; the server list shows **Co-op** next to the server.
- The story world stays: police, random events, trains and traffic work like in the story.
- Missions are shared: the people of a mission are shown to the players near it.
- **Together, not one after the other:** cutscenes and mission buttons (doors, windows, knocking) wait on their first frame until the other story player gets there too, then play for both.
- **Votes:** skip a cutscene when everyone presses skip; dialogue choices (talk, insult, accept, decline...) go to the most chosen option.
- Players who are not Jason or Lucia wait during story cutscenes and are brought to the story players afterwards.

**This mode is experimental**: it was built from two test sessions and keeps changing. Read what works, what you need and what can go wrong: **[docs/COOP.md](docs/COOP.md)** · [العربية](docs/COOP.ar.md).

### ✅ Sign in with Fluxer (optional)
Get a **verified** name on servers and keep your **character, look and stats** (kills, deaths, duel wins) online: sign in on any PC and they come back. Your password stays with Fluxer, and everything works without an account too.

Full history: [CHANGELOG.md](CHANGELOG.md).

---

## Status

| Area | State |
|---|---|
| Player and vehicle sync, chat, Server Browser, hosting by link | ✅ Used in real sessions (LarpCity and VODKA) |
| PvP (shots, damage, weapons on copies, kill feed) | 🧪 In testing (fixed from test logs in 0.2.0–0.4.0) |
| MP character, respawn at spawn points, death screen, notifications, scoreboard key | 🧪 In testing (0.5.0–0.6.0) |
| Chat commands, admins, Light World | 🧪 In testing (0.6.0) |
| Proximity voice chat | 🧪 In testing (0.6.0) |
| Teleport in a vehicle, 1v1 duels and their settings, stereo voice, stats, new name and look | 🧪 In testing (0.7.0, built and unit-tested, not yet played) |
| Weapons and shots on copies, fist fights, getting out of cars, hair and face | 🧪 Rebuilt from test logs in 0.10.0, not yet played |
| Leaning out of the car window when shooting from a car | 🧪 New in 0.11.0, not yet played |
| Traffic clearing out of sight only, trains left alone, `trains` setting | 🧪 New in 0.12.0, in testing |
| Real hit damage, fair hit cap, fist fights, no slow motion, cars that only their owner can wreck, getting in and out of cars | 🧪 Fixed from the 0.12.0 test session in 0.13.0, not yet played |
| Aim at what the crosshair hits, drive-by shot sound, `G` only when you look at a player | 🧪 New in 0.13.0, not yet played |
| Shared NPCs and zones (`shared_people`, on by default since 0.13.0) | 🧪 In testing (safer limits since 0.9.0) |
| Fluxer sign-in, server list on Cloudflare | ✅ Live |
| Character, look and stats saved with your account | 🧪 New in 0.13.0, in testing |
| Sky camera at Host, Join and Leave | 🧪 New in 0.14.0, in testing |
| Empty World: random street cars stopped at the source, police and ambulances kept; Light World clears street walkers only | 🧪 New in 0.14.0, in testing (a few street cars still appear; the log now shows where from) |
| Money, saved weapons, admin give/take, shared dropped weapons | 🧪 New in 0.14.0, not yet played |
| Game icons built from your own game files | 🧪 New in 0.14.0, in testing |
| Weapons: only real drops, name above the weapon, no duplicates, weapons kept after death | 🧪 Rebuilt in 0.15.0, first tests played |
| Weapons stay in your hand (no more falling out, aiming or not) | ✅ Fixed in 0.16.0, tested in game |
| Smoother players and cars (lower delay, newest-only sending, distance tiers, driver swaps) | 🧪 New in 0.15.0, not yet played |
| Always-on server: update countdown banner, automatic rejoin, logs, console, Linux deploy | 🧪 New in 0.15.0, not yet run on a live server |
| New look for every menu and overlay | 🧪 New in 0.15.0, seen in game, in testing |
| **Co-op story mode**: Jason and Lucia one player each, shared missions, Co-op in the server list, 6 players at most | ⚗️ **Experimental**, new in 0.17.0, two test sessions played |
| Co-op: cutscenes start together, skip vote, waiting players brought over | ⚗️ **Experimental**, cutscene waiting seen working in game (0.17.0) |
| Co-op: mission buttons together, dialogue choice vote, story character in a player's seat | ⚗️ **Experimental**, new in 0.17.0, not yet played |
| Co-op: chapter 1 (only Jason); a second Jason or Lucia switches to the free one or helps with their own character, no kick | ⚗️ **Experimental**, new in 0.17.1, not yet played |
| Paused players (ESC) stay visible with "(paused)" | 🧪 New in 0.17.0, in testing |
| Weapon drop fixes (refused drops, weapon left on the ground, removed weapons), car entry, wrecked car copies | 🧪 Fixed from the 0.16.0 test session in 0.17.0, not yet played |

**Known limits**
- Only the game version that LarpCity and VODKA run (the game addresses are version-specific).
- Duels need an MP character. Jason and Lucia respawn at the hospital, which would end a duel.
- With the **Duel Set** option, its weapons stay in your inventory after the duel: the game has no proven call that removes one weapon, and a wrong guess could take your own weapons too. That's why your own weapons are the default.
- The invite chime is made by the mod (no game UI sound could be confirmed for this build).
- Icons are built from your own game files (`mods\ViceLink\icons.rgba`) the first time the mod starts. If the mod can't find the game files, weapons show as text.
- Money lives on the server, not in the story wallet: the game's own cash is not changed. Other items (not weapons) are not saved yet.
- A dropped weapon is a real object only for the one who dropped it; the others see its name on the ground. The weapon's own ammo is not carried over (the game keeps ammo per type, not per weapon).
- Weapon attachments are not shared with other players and not put back on returned weapons: the only call that reads them makes the game drop the weapon.
- After a server update that changes the Vice Link version, players must update the mod before they can rejoin.
- **Co-op is experimental.** Each player's game runs its own copy of the story; Vice Link keeps them in step but can't share everything yet (street cars, phone calls, every mission). Full list: [docs/COOP.md](docs/COOP.md).

---

## Roadmap

**Where we are:** `0.17.1`. Playing together already works: players, cars, chat, voice, PvP, duels, hosting by link, the server list, and an experimental story Co-op. Every `0.x` release is a test build that fixes what the last test session showed.

**Version 1.0** comes when every step below works in real sessions, not only in tests.

| Step | What it brings | State |
|---|---|---|
| **0. A calm, stable world** | Nothing vanishes in front of you, trains run normally, no slow motion, no story calls or companions in the way | 🧪 In `0.17.1`, in testing |
| **1. Your account** | Sign in once (Fluxer) and keep your character, look and stats on every server and every PC | 🧪 In `0.17.1`, in testing |
| **2. One shared world** | The server splits the map into areas. Everyone near you sees the same people, loaded bit by bit with safe limits, so nothing freezes or crashes | 🧪 Distance tiers for players and cars in `0.15.0`; shared people by area 📐 designed |
| **3. Shared traffic and police** | The same cars, drivers and police for everyone, with their real looks | 📐 Designed |
| **4. Your things, saved online** | Money, weapons and your own cars in a garage, kept on the server so they can't be faked | 🧪 Money and weapons in `0.17.1`, in testing; cars and items 📐 designed |
| **5. Homes** | Buy a house or an apartment, see it on the map, store what you own, and come back to it every session | 📐 Designed |
| **6. Shared trains** | The same trains for everyone, on time and in the same place | 📐 Designed |

**What we aim for:** a living Vice City online, where you and your friends share the same streets, keep what you earn and have a place to call home. Free, open-source and safe: when you host by link, your IP stays hidden.

---

## Hosting

- **In game:** **Host** in the menu. With Cloudflare Tunnel on (the default) you get a link to send to friends.
- **Co-op (Experimental):** tick **Co-op** on the Host page, or `coop = true` in `server.ini`. A Co-op server holds 6 players at most. See [docs/COOP.md](docs/COOP.md).
- **Dedicated server:** run `server\vicelink-server.exe`. The first start writes `server.ini` next to it (PvP, teleport mode, spawn points, duels, admin password, voice range, log days). Type `help` in its window for the console commands.
- **Always-on server (Linux):** Docker or systemd, with a deploy script that announces the update in game, backs up, switches and rolls back on failure. Full guide: [docs/HOSTING.md](docs/HOSTING.md) · [العربية](docs/HOSTING.ar.md).
- **Your own server list:** `vicelink-master` (`master/`) or the Cloudflare Worker in [`cloud/`](cloud/README.md).

---

## Reporting bugs

**The full guide for testers:** [TESTING.md](TESTING.md) · [العربية](TESTING.ar.md).

1. When something goes wrong, write down **the time on your PC clock**, what you did and what you expected.
2. **Close the game**, then zip these files from `mods\ViceLink\` on **every** player's PC:
   ```
   ViceLink.log
   ViceLink.old.log   (if it is there)
   profile.log        (the host's is enough)
   ```
3. Open a **[Bug report](https://git.gtahub.st/NextMP/ViceLink/issues/new)** and drag the zip into it (or send it to the person who gave you the mod).

The log holds no passwords, friend key or IP address. Never send `mp.ini`, `account.dat`, `server.ini` or `economy.txt`.

Tags in the log: `[sky]`, `[empty_world]`, `[economy]`, `[weapons]`, `[smooth]`, `[server]`, `[duel]`, `[combat]`, `[character]`, `[teleport]`, `[voice]`, `[world]`.

---

## Building from source

Requires the Rust MSVC toolchain on Windows. The server and the master service also build on Linux.

```powershell
# Mod (target\release\ViceLink.dll), server and server list
cargo build --release -p vicelink-mp -p vicelink-mp-server -p vicelink-master

# All tests (single-threaded: tests share global state)
cargo test --release --workspace -- --test-threads=1
```

| Path | Contents |
|---|---|
| `mp/` | The mod (`ViceLink.dll`): network, sync, HUD, menu, duels, voice |
| `mp-server/` | Dedicated server (`vicelink-server`), tunnel bridge, Docker deploy |
| `master/` | Server-list service (`vicelink-master`) |
| `cloud/` | Cloudflare Worker + D1: server list, Fluxer sign-in, profiles |
| `crates/vicelink-mp-proto` | Wire protocol v3 |
| `crates/vicelink-game` | Game memory, entities, vehicles, peds, pose |
| `crates/vicelink-hookhub` | Shared tick, Present and skinning hooks |
| `crates/vicelink-mp-ui` | Menu and HUD drawing |
| `config/rvas.json` | Game addresses for the game version LarpCity and VODKA run |

The crate names keep the upstream `gottwoapples-` prefix so the history stays easy to follow; the files they build are named Vice Link.

---

## Credits & license

- **[GotTwoApples](https://github.com/TideOPL/GotTwoApples)** by **TideOPL** and **Andy** ([AUTHORS.md](AUTHORS.md)): Vice Link is built from their development version. Thank you!
- **[menyoo-dx12](https://github.com/joeplenty/menyoo-dx12)** by **joeplenty**: parts of the game layer (MIT).
- **[VISE](https://github.com/letilav0/VISE)** by **letilav0**: natives research (MIT).
- **[Kerosene](https://github.com/ACDevkit/Kerosene)** by ACDevkit and contributors: the character list and the body-switch technique (MIT).
- **SparkIV** by **reditec** and contributors: the readers for the game's archives and textures that build the icons are ports of its code (GPL-3.0).
- **[cloudflared](https://github.com/cloudflare/cloudflared)** by **Cloudflare, Inc.**: the tunnel client in the FULL zip (Apache-2.0, unmodified and signed by Cloudflare).

Vice Link is free software under the **GNU General Public License v3.0 or later**. See [LICENSE](LICENSE), [NOTICE.md](NOTICE.md) and [LICENSES/](LICENSES/).

**Credit required** ([LICENSE-ATTRIBUTION.md](LICENSE-ATTRIBUTION.md), GPL-3.0 §7(b)/(c)): anyone who shares this project or a work based on it must keep the line *"Based on GotTwoApples by TideOPL and contributors: https://github.com/TideOPL/GotTwoApples"* and mark modified versions as modified.
