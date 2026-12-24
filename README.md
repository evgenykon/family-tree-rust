# family-tree-rust

Приложение (iOS, macOS и Windows) для просмотра семейного древа из файлов «Древа Жизни» (Genery Software).

* **Rust-ядро** (`crates/at5`) — разбор `.at5` (SQLite-база «Древа Жизни 5»): персоны, семьи, события, даты, места, фотографии + раскладка дерева по поколениям.
* **Приложение iOS + macOS** (`ios/`) — SwiftUI: графическое дерево (Canvas + жесты), список людей с поиском, карточка персоны (фото, даты, события, родственники), импорт папки с `.at5` и `.files`.

## Структура

```
Cargo.toml                 # workspace
crates/at5/                # библиотека разбора .at5 + модель + раскладка
  src/parse.rs             # парсер SQLite-схемы «Древа Жизни 5»
  src/model.rs             # модель данных (serde, camelCase JSON)
  src/layout.rs            # раскладка дерева (поколения × порядок)
  src/edit.rs              # правка фото в .at5: документы, привязки, файлы
  src/fixture.rs           # синтетическое древо для тестов
crates/at5-cli/            # CLI: summary | dump | layout
crates/ffi/                # C ABI: ft_load(path) -> JSON, ft_free, ft_version
crates/windows-app/        # Windows-приложение (egui/eframe, бинарник FamilyTree.exe)
  examples/make_fixture.rs # генератор тестового древа .at5 с картинками
ios/FamilyTree/            # SwiftUI-приложение
ios/project.yml            # проект XcodeGen
scripts/build-rust-ios.sh  # сборка Rust под iOS + XCFramework (device + simulator)
scripts/build-rust-mac.sh  # сборка Rust под macOS + XCFramework (arm64 + x86_64)
.github/workflows/ci.yml   # cargo test, сборка XCFramework, xcodebuild (симулятор), Windows-сборка
```

## Как устроен .at5

`.at5` — обычная SQLite 3. Логическая таблица в EAV-таблице — колонка `rec_table`:
`4` — документы, `7` — события, `13` — персоны, `14` — места.

* Имена/строки: `ValuesStr` (`f_id` 64 фамилия, 65 другая фамилия, 66 имя, 67 отчество, 73 профессия, 85 телефон, 86 email, 89 примечание).
* Даты: `ValuesDates` (`type`: 0 точная, 1/2 приблизительная, 4/10 период).
* Связи: `EventDetails` + `EventRoles` + `EventTypes`.
  * Рождение (`BIRT`): главная роль (есть и мужское, и женское имя роли) — ребёнок; роли с мужским/женским именем — отец/мать.
  * Брак (`MARR`): мужская роль — муж, женская — жена.
  * Смерть (`DEAT`): главная роль — персона.
* Фотографии: `Documents.path` (имя файла в каталоге `<имя базы>.files`) + `DocumentDetails` (к какому объекту привязан документ).
* Места: `Places` (иерархия `parent_id`), названия — `ValuesStr` `rec_table=14`, `f_id` 93/94.

`.at4` — старый формат «Древа Жизни 4» на движке ComponentAce Absolute Database (заголовок `ABS0LUTEDATABASE`), не SQLite. Сейчас детектируется и выдаётся понятная ошибка; для просмотра нужна конвертация в `.at5`.

## Сборка

Требуется Rust (targets `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `x86_64-apple-ios`, `aarch64-apple-darwin`, `x86_64-apple-darwin`), Xcode, XcodeGen.

```bash
# 1. Rust-ядро + XCFramework
bash scripts/build-rust-ios.sh

# 2. Проект Xcode и приложение для симулятора
cd ios && xcodegen generate && cd ..
xcodebuild -project ios/FamilyTree.xcodeproj -scheme FamilyTree \
  -configuration Debug -sdk iphonesimulator \
  -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO build
```

Для запуска на устройстве нужен Development Team в `ios/project.yml` (`DEVELOPMENT_TEAM`) и подпись.

### macOS

```bash
bash scripts/build-rust-mac.sh
cd ios && xcodegen generate && cd ..
xcodebuild -project ios/FamilyTree.xcodeproj -scheme FamilyTreeMac \
  -configuration Debug -destination 'platform=macOS' CODE_SIGNING_ALLOWED=NO build
open ios/build/DerivedDataMac/Build/Products/Debug/FamilyTreeMac.app
```

macOS-версия использует тот же SwiftUI-код (`Platform.swift` прячет разницу UIImage/NSImage), данные импорта хранит в `~/Library/Application Support/FamilyTree/Import/`.

### Windows

Требуется Rust (MSVC toolchain на Windows; локально годится и `x86_64-pc-windows-gnu` + mingw-w64) — Xcode/Swift не нужны.

```powershell
cargo run -p family-tree-windows            # отладочный запуск
cargo build --release -p family-tree-windows
target\release\FamilyTree.exe              # готовый бинарник (один exe, без зависимостей)

# тестовое древо для проверки (необязательно)
cargo run -p family-tree-windows --example make_fixture -- C:\temp\ft-fixture
set FTR_TREE_FOLDER=C:\temp\ft-fixture
target\release\FamilyTree.exe
```

Данные Windows-версии: `%APPDATA%\FamilyTree\` — `config.json` (избранная персона, основные фото/версии, выбранные модели, API-ключ OpenRouter), `Import\` (копии импортированных древ), `logs\app.log` (ошибки и отладочные события). Открыть папку с древом можно напрямую через `FTR_TREE_FOLDER` (без копирования). В GitHub Actions Windows-сборка (job `windows-build`) кладёт `FamilyTree-windows-x64.zip` в артефакты.

Что умеет Windows-версия (паритет с macOS):

* вкладки «Дерево» (колесо — масштаб, перетаскивание — сдвиг, клик по карточке — персона; карточки с мини-фото, золотая рамка избранной, фиолетовая рамка — есть улучшенная версия) и «Люди» (поиск по имени/фамилии/году);
* карточка персоны: шапка с фото, даты, места, профессия, контакты, доп. поля, семья (переход по родственникам), события с таймлайном и фото, заметка, галерея фото (клик — просмотр, правый клик — «Сделать основным» / «Заменить» / «Удалить», плитка «＋ Добавить»);
* просмотрщик фото: зум колесом/перетаскиванием, ←/→ — соседние фото, Esc — закрыть, версии (оригинал + улучшенные) с выбором основной, «＋ Версия…» с диска, «✎ Заменить…», «🗑 Удалить» (в режиме улучшенной удаляется только версия), «💾 Сохранить…»;
* настройки → OpenRouter: проверка ключа, загрузка списков моделей с фильтром, выбор текстовой и image-модели; кнопка «✦ Улучшить (ИИ)» в просмотрщике с редактируемым промптом (результат — новая версия `<имя>.enhanced-<ts>.<ext>` в `.files`);
* правка фото идёт только в импортированную копию (`%APPDATA%\FamilyTree\Import\`), оригинальная папка не меняется.

## Настройки ИИ

Кнопка ⚙︎ в тулбаре (и на стартовом экране) открывает модалку «Настройки»:
провайдер **OpenRouter** — поле API-ключа, кнопка «Проверить и сохранить» (проверка `GET /api/v1/key`, ключ пишется в Keychain), после успешной проверки загружается `GET /api/v1/models` и появляются два выпадающих списка: **текстовая модель** (`output_modalities` содержит `text`) и **модель генерации изображений** (`output_modalities` содержит `image`); выбор хранится в `UserDefaults` (`openrouter.textModel`, `openrouter.imageModel`).

## CLI

```bash
cargo run -p at5-cli -- summary path/to/tree.at5
cargo run -p at5-cli -- dump    path/to/tree.at5 tree.json
cargo run -p at5-cli -- layout  path/to/tree.at5
```

## Как пользоваться приложением

1. Скопируйте папку с древом (`.at5` и каталог `.files` рядом) на iPhone (AirDrop / Finder / Files).
2. В приложении нажмите «Выбрать папку с древом» и выберите эту папку (можно выбрать и сам файл `.at5`, тогда фото не подтянутся).
3. Вкладка «Дерево» — граф с масштабированием (pinch) и панорамированием; тап по карточке открывает персону.
4. Вкладка «Люди» — список с поиском по имени/фамилии/году.
5. На дереве карточки показывают мини-фото (первое фото персоны) или инициалы; вид открывается подогнанным по высоте и отцентрирован на персоне с максимумом потомков (`layout.focus`).
6. В карточке персоны кнопка-звёздочка в тулбаре делает её **избранной**: дерево при открытии центрируется на ней (золотая рамка и ★ на карточке). Повторное нажатие снимает отметку; выбор хранится в UserDefaults (`favoritePersonId`). Отладочный `FTR_FOCUS` имеет приоритет над избранной.
7. Фото в карточке персоны можно **заменить** (контекстное меню по миниатюре → «Заменить фото…», файл пишется поверх существующего с тем же именем) и **добавить** (плитка «+ Добавить» → в `.files` копируется файл, в `.at5` пишется документ `Documents` + привязка `DocumentDetails` к персоне, древо перечитывается). Правки идут только в импортированную копию в `Application Support/FamilyTree/Import/`, оригинал в исходной папке не меняется.
8. **Улучшение фото (ИИ)**: в просмотрщике кнопка с волшебной палочкой (`wand.and.stars`) открывает окно с предустановленным (редактируемым) промптом; по «Сгенерировать» фото уходит в выбранную в настройках image-модель OpenRouter (`POST /api/v1/chat/completions`, `modalities: ["image","text"]`, картинка data-URL в `image_url`), результат сохраняется рядом в `.files` как `<имя>.enhanced-<timestamp>.<ext>` (каждая генерация — новая версия). В просмотрщике все версии листаются: панель «‹ Оригинал / Улучшение N из M ›», клавиши ←/→ на macOS, свайп на iOS; у улучшенной версии — фиолетовая рамка. Улучшенная версия **не заменяет** оригинал в галерее — у миниатюры (в галерее и на дереве) появляется фиолетовая рамка; удаление в режиме улучшенной удаляет только эту версию.

9. **Основная версия фото**: в просмотрщике кнопка `checkmark.seal` («Сделать основной») назначает текущую версию (улучшение или оригинал) для всех предпросмотров — миниатюр галереи, аватаров и карточек дерева (выбор хранится в `UserDefaults` `photoMainVersion`, docId → имя файла). Просмотрщик открывается сразу на основной версии; при удалении выбранного улучшения основным снова становится оригинал.

Отладочные переменные окружения (iOS: с префиксом `SIMCTL_CHILD_`, macOS: напрямую в `open --env`, Windows: в окружении процесса):
`FTR_OPEN_PERSON=<id>` — открыть карточку персоны сразу;
`FTR_TAB=1` — открыть вкладку «Люди»;
`FTR_TREE_FOLDER=/path/to/folder` — открыть папку с древом напрямую, без копирования;
`FTR_FOCUS=<id>` — центрировать дерево на указанной персоне;
`FTR_PHOTO=<docId>` — открыть карточку сразу с просмотром фото (вместе с `FTR_OPEN_PERSON`);
`FTR_SETTINGS=1` — сразу открыть окно настроек (Windows);
`FTR_PROMPT=1` — сразу открыть окно промпта ИИ-улучшения в просмотрщике (Windows);
`FTR_LOG=1` — дублировать лог в stdout (Windows).

## API Rust-ядра

C ABI (`crates/ffi`):

```c
char *ft_load(const char *path); // {"ok":true,"data":{dataset,layout}} | {"ok":false,"error":"..."}
void ft_free(char *ptr);
const char *ft_version(void);
```
