# family-tree-rust

Приложение (iOS и macOS) для просмотра семейного древа из файлов «Древа Жизни» (Genery Software).

* **Rust-ядро** (`crates/at5`) — разбор `.at5` (SQLite-база «Древа Жизни 5»): персоны, семьи, события, даты, места, фотографии + раскладка дерева по поколениям.
* **Приложение iOS + macOS** (`ios/`) — SwiftUI: графическое дерево (Canvas + жесты), список людей с поиском, карточка персоны (фото, даты, события, родственники), импорт папки с `.at5` и `.files`.

## Структура

```
Cargo.toml                 # workspace
crates/at5/                # библиотека разбора .at5 + модель + раскладка
  src/parse.rs             # парсер SQLite-схемы «Древа Жизни 5»
  src/model.rs             # модель данных (serde, camelCase JSON)
  src/layout.rs            # раскладка дерева (поколения × порядок)
crates/at5-cli/            # CLI: summary | dump | layout
crates/ffi/                # C ABI: ft_load(path) -> JSON, ft_free, ft_version
ios/FamilyTree/            # SwiftUI-приложение
ios/project.yml            # проект XcodeGen
scripts/build-rust-ios.sh  # сборка Rust под iOS + XCFramework (device + simulator)
scripts/build-rust-mac.sh  # сборка Rust под macOS + XCFramework (arm64 + x86_64)
.github/workflows/ci.yml   # cargo test, сборка XCFramework, xcodebuild (симулятор)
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

Отладочные переменные окружения (iOS: с префиксом `SIMCTL_CHILD_`, macOS: напрямую в `open --env`):
`FTR_OPEN_PERSON=<id>` — открыть карточку персоны сразу;
`FTR_TAB=1` — открыть вкладку «Люди»;
`FTR_TREE_FOLDER=/path/to/folder` — открыть папку с древом напрямую, без копирования;
`FTR_FOCUS=<id>` — центрировать дерево на указанной персоне;
`FTR_PHOTO=<docId>` — открыть карточку сразу с просмотром фото (вместе с `FTR_OPEN_PERSON`).

## API Rust-ядра

C ABI (`crates/ffi`):

```c
char *ft_load(const char *path); // {"ok":true,"data":{dataset,layout}} | {"ok":false,"error":"..."}
void ft_free(char *ptr);
const char *ft_version(void);
```
