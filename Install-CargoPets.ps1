[CmdletBinding()]
param(
    [string] $ExecutablePath,
    [string] $InstallDirectory = [IO.Path]::Combine(
        [Environment]::GetFolderPath('LocalApplicationData'), 'Programs', 'CargoPets'
    ),
    [string] $ShortcutDirectory = [Environment]::GetFolderPath('DesktopDirectory')
)

$ErrorActionPreference = 'Stop'

if (!$ExecutablePath) {
    $ExecutablePath = Join-Path $PSScriptRoot 'CargoPets.exe'
    if (!(Test-Path -LiteralPath $ExecutablePath -PathType Leaf)) {
        $ExecutablePath = Join-Path $PSScriptRoot 'targeteleaseCargoPets.exe'
    }
}
if (!(Test-Path -LiteralPath $ExecutablePath -PathType Leaf)) {
    throw 'CargoPets.exe не найден. Распакуйте приложение рядом со скриптом или выполните cargo +stable build --release --locked.'
}

$source = (Resolve-Path -LiteralPath $ExecutablePath).ProviderPath
$install = [IO.Directory]::CreateDirectory($InstallDirectory).FullName
$desktop = [IO.Directory]::CreateDirectory($ShortcutDirectory).FullName
$binary = Join-Path $install 'CargoPets.exe'

if (![string]::Equals($source, $binary, [StringComparison]::OrdinalIgnoreCase)) {
    $stage = Join-Path $install ([IO.Path]::GetRandomFileName())
    try {
        [IO.File]::Copy($source, $stage)
        if ([IO.File]::Exists($binary)) {
            [IO.File]::Replace($stage, $binary, [NullString]::Value)
        } else {
            [IO.File]::Move($stage, $binary)
        }
    } finally {
        if ([IO.File]::Exists($stage)) {
            [IO.File]::Delete($stage)
        }
    }
}

$shortcutPath = Join-Path $desktop 'CargoPets.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $binary
$shortcut.WorkingDirectory = $install
$shortcut.IconLocation = "$binary,0"
$shortcut.Description = 'Питомец для рабочего стола Windows'
$shortcut.Save()

Get-Item -LiteralPath $shortcutPath
