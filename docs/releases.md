# Публикация релизов CargoPets

Workflow [Windows release](../.github/workflows/release.yml) запускается при отправке тега `vA.B.C` в GitHub.
Версия состоит из трёх числовых компонентов от `0` до `65535` без суффикса.
Создайте тег на коммите, в котором уже присутствует workflow.

```powershell
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions проверяет форматирование, Clippy, тесты и Rustdoc, затем собирает приложение для `x86_64-pc-windows-msvc` со стабильным Rust и `Cargo.lock`.
Для релизной сборки workflow передаёт версию из тега через `CARGOPETS_RELEASE_VERSION`.
Эта версия записывается в свойства `CargoPets.exe`, свойства установщика и запись установленного приложения в Windows.
При локальной сборке без этой переменной свойства `CargoPets.exe` получают версию из [Cargo.toml](../Cargo.toml).
Workflow собирает графический установщик через [Inno Setup](../installer/CargoPets.iss) и сверяет версии обоих EXE с тегом.
Проверки охватывают регистрацию в списке приложений, первичную установку в выбранную папку, запуск из меню «Пуск», сохранение пути и языка при обновлении, установку без ярлыков, оба значка и удаление.
При обновлении установщик дописывает `--autostart` к старой записи Run, если путь совпадает с установленным EXE и итоговая команда не длиннее 260 кодовых единиц UTF-16.
При удалении проверяются оба формата команды текущей копии.
Проверьте тихий вход в Windows после обновления и сохранение регистрации другой копии.
Для ZIP проверяются запуск после распаковки, отсутствие новой регистрации или ярлыков и обновление рядом с зарегистрированной установкой.
После успешных проверок он публикует GitHub Release с автоматически сформированными примечаниями и назначает его последним релизом.

Проверка в приложении читает тег последнего опубликованного релиза через GitHub REST API.
При скачивании CargoPets сверяет имя, версию, размер и SHA-256 установщика со сведениями о выбранном релизе.
Тихое обновление закрывает приложение перед заменой EXE и запускает его из той же папки после работы установщика.
Для копии, запущенной вне папки зарегистрированной установки, обновление заменяет только `CargoPets.exe`.

- `CargoPets-Setup-x64.exe` устанавливает приложение для текущего пользователя, предлагает выбор языка, папки, двух ярлыков и цвета значка, регистрирует CargoPets в списке приложений и может запустить его при завершении.
- `CargoPets-windows-x64.zip` содержит готовый к запуску после распаковки `CargoPets.exe` и `LICENSE`.

Стабильное имя установщика используется в [прямой ссылке на скачивание](https://github.com/Koynovigor/CargoPets/releases/latest/download/CargoPets-Setup-x64.exe).
Ссылка становится доступна после первой публикации.

При первой установке мастер предлагает язык интерфейса Windows и выбирает английский, если подходящего перевода нет.
Выбранный язык становится языком приложения, если пользователь ещё не задал его в CargoPets.
Обновления зарегистрированной и переносимой копий сохраняют прежнюю настройку языка.
Штатные строки на упрощённом китайском берутся из [официального перевода Inno Setup](../installer/ChineseSimplified.isl), поставляемого с исходным кодом CargoPets.

## Локальная сборка

Запустите команды из корня проекта, указав версию релиза и путь к Inno Setup 6.5 или новее.

```powershell
$env:CARGOPETS_RELEASE_VERSION = '0.1.0'
cargo +stable build --release --locked --target x86_64-pc-windows-msvc
$output = New-Item -ItemType Directory -Force target/distribution
$compiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe'
& $compiler "/DAppVersion=$env:CARGOPETS_RELEASE_VERSION" "/O$($output.FullName)" installer/CargoPets.iss
Compress-Archive -LiteralPath 'target/x86_64-pc-windows-msvc/release/CargoPets.exe', 'LICENSE' `
    -DestinationPath (Join-Path $output.FullName 'CargoPets-windows-x64.zip') -Force
```

Для проверки регистрации и запуска передайте оба файла скрипту [Test-Distribution.ps1](../installer/Test-Distribution.ps1) в тестовой учётной записи Windows.

```powershell
./installer/Test-Distribution.ps1 -SetupPath target/distribution/CargoPets-Setup-x64.exe `
    -PortableZip target/distribution/CargoPets-windows-x64.zip
```

## Подпись Windows

GitHub принимает установщик и архив без Authenticode.
SmartScreen может показать предупреждение, а политика организации или Smart App Control может заблокировать запуск.
Для подписанного релиза нужна доверенная Windows подпись издателя с меткой времени для приложения и установщика.
[Варианты подписи Windows](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options) · [Репутация SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
