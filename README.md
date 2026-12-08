# CargoPets

Стартовый бинарный проект на Rust 2024 без внешних зависимостей. При запуске печатает
`Hello, world!`.

## Подготовка

Для разработки используйте актуальный стабильный Rust. [Установка rustup](https://rust-lang.org/tools/install/)

На Windows с toolchain MSVC установите Visual Studio C++ Build Tools и Windows SDK.
[Требования MSVC в документации rustup](https://rust-lang.github.io/rustup/installation/windows-msvc.html)

Установите стабильный toolchain с компонентами для проверок.

```text
rustup toolchain install stable --component rustfmt --component clippy
```

Если стабильный toolchain уже установлен, обновите его командой `rustup update stable`.

## Сборка и запуск

Выполните из корня репозитория.

```text
cargo +stable build --locked
cargo +stable run --locked
```

При запуске программа выводит следующую строку.

```text
Hello, world!
```

## Проверки

```text
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --all-targets -- -D warnings
cargo +stable test --locked
```

## Документация по разработке

- [Правила репозитория](AGENTS.md) и [план текущей задачи](PLAN.md)
- [Ведение задачи](docs/agent-workflows/codex-milestone-workflow.md)
- [Правила документации](docs/agent-workflows/codex-documentation-rules.md)
- [Выбор и порядок проверок](docs/agent-workflows/codex-validation-workflow.md)
