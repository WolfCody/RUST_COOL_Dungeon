# Dzek: Beneath the Red Moon

**Русский** · [English](README.en.md)

**Подземелье. Фонарик. Всё происходит в реальном времени.**

**Dzek: Beneath the Red Moon** («Джек: Под красной луной») — фанатская 3D-версия на основе **Shattered Pixel Dungeon** от **DzekiWolf**. Вместо пошагового боя здесь 3D-экшен от первого лица в реальном времени: исследуй коридоры с фонариком, возвращайся в Wolf Haven и сразись с Великим Волком под Красной луной. Игра в альфе для **Android**. Симуляция работает на Rust, а Java и LibGDX обеспечивают часть интерфейса и рендера.

*Прежнее название проекта: Rust Dungeon (RUST COOL Dungeon).*

**[Скачать Android-альфу](https://github.com/WolfCody/RUST_COOL_Dungeon/releases)** · [Сборки Android](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/workflows/android.yml?query=branch%3Amain0) · [Сообщить об ошибке](https://github.com/WolfCody/RUST_COOL_Dungeon/issues/new) · [DzekiWolf на YouTube](https://youtube.com/@dzekiwolf)

*Independent Android retro-horror FPS project by DzekiWolf. [English technical overview](docs/PROJECT_OVERVIEW.md).*

<p align="center">
  <img src="docs/media/cover.svg" alt="Dzek: Beneath the Red Moon by DzekiWolf — Android retro-horror FPS" width="1200">
</p>

## Кадры из игры

Кадры из тестовых Android-сборок. Интерфейс может меняться.

[![Великий Волк Джек с мечом в красном руническом круге](docs/media/red-moon-dzek.webp)](docs/media/red-moon-dzek.webp)

*Великий Волк Джек в «Красной луне». Чистый кадр из LAB без интерфейса.*

[![Меч «Берсерк» и красная луна над двором](docs/media/berserk-red-moon.webp)](docs/media/berserk-red-moon.webp)

*«Берсерк» под красной луной.*

[![Трёхмерная модель Волка Оператора в режиме осмотра](docs/media/wolf-operator-studio.webp)](docs/media/wolf-operator-studio.webp)

*Волк Оператор в режиме осмотра модели.*

<details>
<summary>Ещё четыре кадра из альфы</summary>

[![Каменный коридор, освещённый фонариком, с сенсорным HUD](docs/media/dungeon-flashlight-corridor.webp)](docs/media/dungeon-flashlight-corridor.webp)

*Луч фонарика в подземелье: вид от первого лица и сенсорное управление.*

[![Свет фонарика на стене и дверном проёме подземелья](docs/media/dungeon-flashlight-doorway.webp)](docs/media/dungeon-flashlight-doorway.webp)

*Фонарик у прохода в подземелье.*

[![Каменный коридор с сенсорным интерфейсом и панелью диагностики](docs/media/alpha-dungeon-hud.webp)](docs/media/alpha-dungeon-hud.webp)

*Сенсорное управление и панель разработчика в подземелье.*

[![Взгляд на шахту у лифта с интерфейсом от первого лица](docs/media/alpha-lift-approach.webp)](docs/media/alpha-lift-approach.webp)

*Подход к лифту в 3D.*

</details>

<details>
<summary>Кадры из ранних сборок (7)</summary>

[![FPS-режим с мечом «Берсерк» в тёмном подземелье](docs/media/berserk-dungeon.webp)](docs/media/berserk-dungeon.webp)

*«Берсерк» в подземелье: вид от первого лица и сенсорное управление.*

[![Тёмный коридор с подсвеченным проходом и интерфейсом FPS](docs/media/bodycam-corridor.webp)](docs/media/bodycam-corridor.webp)

*Зерно камеры, глубина и свет в узких коридорах.*

[![«Берсерк» во дворе с каменными стенами под ночным небом](docs/media/berserk-courtyard.webp)](docs/media/berserk-courtyard.webp)

*Двор под ночным небом. Кадры из тестовых сборок, интерфейс может меняться.*

[![Взгляд в тёмную шахту между каменными стенами](docs/media/stone-shaft.webp)](docs/media/stone-shaft.webp)

*Каменная шахта.*

[![Узкий коридор и модель «Джек Потрошитель» с красными деталями](docs/media/dzek-corridor.webp)](docs/media/dzek-corridor.webp)

*«Джек Потрошитель» в коридоре.*

[![Каменный коридор с мини-картой в верхнем правом углу](docs/media/minimap-corridor.webp)](docs/media/minimap-corridor.webp)

*Мини-карта в FPS-режиме.*

[![Машина с белыми полосами на стоянке под ночным небом](docs/media/night-parking.webp)](docs/media/night-parking.webp)

*Стоянка под ночным небом.*

</details>

## Клык затмения

В 3D после «Берсерка» переключись ещё раз. «Клык затмения» — вольфрамовая катана, в сплаве которой 50% метеоритного железа. Удерживай «Рассечь» для перекрёстных ударов. «Выпад» достаёт дальше, но требует точного прицела. Парируй в момент удара, чтобы нанести самый сильный ответ.

В **LAB → Red Moon** можно потренироваться против Великого Волка. Клинки меняются и во время дуэли. Присмотрись к красным полосам на камне и береги корону короля дворфов.

**Музыка финальной фазы** — «Saiga Requiem», автор [BaddySpring на Яндекс Музыке](https://share.google/7pVshyd8mbwNUsBZP). В подземелье звучит «Под камнем», в начале боя — «Кровавый меридиан».

## Что внутри

- **3D от первого лица.** Ретро-графика, эффект bodycam, прицеливание касанием и гироскопом.
- **Бои в реальном времени.** В FPS-режиме движение, враги и действия идут без ожидания хода.
- **Зимние праздники в Wolf Haven.** С 1 декабря по 15 января включительно у ёлки можно запустить два салюта. Красная установка зовёт Деда Мороза в синей шубе под «Auld Lang Syne», синяя — Санту в красном под «Silent Night». Для игры записаны отдельные инструментальные версии. На выбор мелодий вдохновил альбом [Flying Home for the Holidays — Fox Amoore и Pepper Coyote](https://peppercoyote.bandcamp.com/album/flying-home-for-the-holidays). [Музыкальные титры](core/src/main/assets/music/WOLF_HAVEN_MUSIC_CREDITS.md).
- **Wolf Haven.** Город между вылазками в подземелье. В тестовых сборках в таверне «Воющий волк» можно сыграть в дартс от первого лица.
- **Wolf Engine.** Rust отвечает за симуляцию, столкновения и подготовку геометрии. Android и LibGDX пока обеспечивают часть интерфейса и рендера, а генератор и сохранения оригинальной кампании ещё не перенесены полностью.

## Как попробовать

1. Открой [Releases](https://github.com/WolfCody/RUST_COOL_Dungeon/releases) и выбери опубликованную альфу.
2. В **Assets** скачай файл `.apk` и установи его на Android.
3. Если нашёл баг, [открой issue](https://github.com/WolfCody/RUST_COOL_Dungeon/issues/new) и укажи версию сборки, модель телефона и шаги воспроизведения.

## Для разработчиков

[Аудит Android, замеры памяти и проверки игрового цикла](docs/ANDROID_RUNTIME_AUDIT.md)

На панели оружия **EMPTY** означает, что магазин можно перезарядить. **LAST** показывает последний магазин, **DRY** подсказывает сменить оружие. При **JAM** нажми перезарядку, даже если запас патронов закончился.

[Архитектура и команды проверок](docs/PROJECT_OVERVIEW.md) · [Сборка под Android](docs/compiling-for-android.md) · [План миграции на Rust](docs/RUST_MIGRATION.md) · [Визуальный стиль](docs/VISUAL_STYLE_GUIDE.md)

## Авторы и лицензии

**Dzek: Beneath the Red Moon** не является официальной версией Shattered Pixel Dungeon. В репозитории есть унаследованные материалы под GPL-3.0-or-later. Отдельные независимые компоненты могут иметь другие условия; лицензия `standalone/` не распространяется на весь проект. [Текст GNU GPL v3](LICENSE.txt) · [Лицензии проекта](docs/LICENSING_AND_CLEAN_REWRITE.md) · [Авторы ассетов](docs/ASSET_ATTRIBUTION.md).
