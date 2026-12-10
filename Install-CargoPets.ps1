[CmdletBinding()]
param(
    [string] $ExecutablePath,
    [string] $InstallDirectory = [IO.Path]::Combine(
        [Environment]::GetFolderPath('LocalApplicationData'), 'Programs', 'CargoPets'
    ),
    [string] $ShortcutDirectory = [Environment]::GetFolderPath('DesktopDirectory'),
    [ValidateSet('system', 'en', 'ru', 'de', 'es', 'fr', 'ja', 'zh-CN')]
    [string] $Language = 'system'
)

$ErrorActionPreference = 'Stop'

function Get-WindowsLanguage {
    switch -Regex ((Get-UICulture).Name) {
        '^zh-(?:Hans(?:-.+)?|CN|SG)$' { return 'zh-CN' }
        '^(ru|de|es|fr|ja)(?:-|$)' { return $Matches[1] }
        default { return 'en' }
    }
}

function Save-Shortcut($Path, $Target, $WorkingDirectory, $Description) {
    if (!('CargoPets.Installation.Shortcut' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;

namespace CargoPets.Installation
{
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")]
    internal class ShellLink {}

    // Методы объявлены в порядке таблицы вызовов IShellLinkW.
    [ComImport, Guid("000214F9-0000-0000-C000-000000000046")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    internal interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder path, int capacity, IntPtr findData, uint flags);
        void GetIDList(out IntPtr idList);
        void SetIDList(IntPtr idList);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder description, int capacity);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string description);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder directory, int capacity);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string directory);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder arguments, int capacity);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string arguments);
        void GetHotkey(out ushort hotkey);
        void SetHotkey(ushort hotkey);
        void GetShowCmd(out int showCommand);
        void SetShowCmd(int showCommand);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder iconPath, int capacity, out int index);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string iconPath, int index);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
        void Resolve(IntPtr window, uint flags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string path);
    }

    public static class Shortcut
    {
        public static void Save(string path, string target, string workingDirectory, string description)
        {
            // Интерфейс Unicode сохраняет переводы вне системной кодовой страницы.
            var link = (IShellLinkW)new ShellLink();
            try
            {
                link.SetPath(target);
                link.SetWorkingDirectory(workingDirectory);
                link.SetIconLocation(target, 0);
                link.SetDescription(description);
                ((IPersistFile)link).Save(path, true);
            }
            finally
            {
                Marshal.FinalReleaseComObject(link);
            }
        }
    }
}
'@
    }

    [CargoPets.Installation.Shortcut]::Save($Path, $Target, $WorkingDirectory, $Description)
}

$hasExplicitLanguage = $PSBoundParameters.ContainsKey('Language')
$locale = $Language
$baseLocale = 'en'
if (!$hasExplicitLanguage -and $env:CARGOPETS_LOCALE) {
    $locale = $env:CARGOPETS_LOCALE
    $baseLocale = 'ru'
} elseif ($locale -eq 'system') {
    $locale = Get-WindowsLanguage
}

$resourceDirectory = Join-Path $PSScriptRoot 'resources'
$strings = ConvertFrom-StringData (Get-Content -LiteralPath (Join-Path $resourceDirectory "$baseLocale.properties") -Encoding UTF8 -Raw)
if ($locale -ne $baseLocale) {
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
Save-Shortcut $shortcutPath $binary $install $strings.INSTALL_SHORTCUT_DESCRIPTION

if ($hasExplicitLanguage) {
    $languageValues = @{
        'system' = 0
        'en' = 1
        'ru' = 2
        'de' = 3
        'es' = 4
        'fr' = 5
        'ja' = 6
        'zh-CN' = 7
    }
    $settings = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\CargoPets')
    try {
        $settings.SetValue('Language', $languageValues[$Language], [Microsoft.Win32.RegistryValueKind]::DWord)
    } finally {
        $settings.Dispose()
    }
}

Get-Item -LiteralPath $shortcutPath
