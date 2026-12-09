[CmdletBinding()]
param(
    [string] $ExecutablePath,
    [string] $InstallDirectory = [IO.Path]::Combine(
        [Environment]::GetFolderPath('LocalApplicationData'), 'Programs', 'CargoPets'
    ),
    [string] $ShortcutDirectory = [Environment]::GetFolderPath('DesktopDirectory')
)

$ErrorActionPreference = 'Stop'

$resourceDirectory = Join-Path $PSScriptRoot 'resources'
$strings = ConvertFrom-StringData (Get-Content -LiteralPath (Join-Path $resourceDirectory 'ru.properties') -Encoding UTF8 -Raw)
$locale = $env:CARGOPETS_LOCALE
if ($null -ne $locale -and $locale -cne 'ru') {
    if ($locale -cnotmatch '\A[A-Za-z0-9]+(?:-[A-Za-z0-9]+)*\z') {
        throw $strings.INSTALL_INVALID_LOCALE
    }
    $translation = ConvertFrom-StringData (Get-Content -LiteralPath (Join-Path $resourceDirectory "$locale.properties") -Encoding UTF8 -Raw)
    foreach ($key in $translation.Keys) {
        if ($strings.Keys -cnotcontains $key) {
            throw ($strings.INSTALL_UNKNOWN_KEY -f $key)
        }
        $strings[$key] = $translation[$key]
    }
}

if (!$ExecutablePath) {
    $ExecutablePath = Join-Path $PSScriptRoot 'CargoPets.exe'
    if (!(Test-Path -LiteralPath $ExecutablePath -PathType Leaf)) {
        $ExecutablePath = Join-Path $PSScriptRoot 'target/release/CargoPets.exe'
    }
}
if (!(Test-Path -LiteralPath $ExecutablePath -PathType Leaf)) {
    throw $strings.INSTALL_MISSING_EXECUTABLE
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
$shortcut.Description = $strings.INSTALL_SHORTCUT_DESCRIPTION
$shortcut.Save()

Get-Item -LiteralPath $shortcutPath
