[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $SetupPath,
    [Parameter(Mandatory)] [string] $PortableZip
)

$ErrorActionPreference = 'Stop'
$SetupPath = (Resolve-Path -LiteralPath $SetupPath).ProviderPath
$PortableZip = (Resolve-Path -LiteralPath $PortableZip).ProviderPath
$workspace = (New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) "cargopets-$([guid]::NewGuid())")).FullName
$installed = Join-Path $workspace 'setup test'
$redirected = Join-Path $workspace 'requested move'
$binary = Join-Path $installed 'CargoPets.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'CargoPets.lnk'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'CargoPets.lnk'
$registration = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{53FD08E2-753D-48A4-AD1B-3940B910DE6B}_is1'
$runEntry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$quiet = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
$arguments = $quiet + "/DIR=`"$installed`""
$preferences = 'HKCU:\Software\CargoPets'
if ((Test-Path $registration) -or (Test-Path $shortcut) -or (Test-Path $startMenu)) {
  throw 'Use a Windows account without an existing CargoPets installation or shortcuts.'
}
if (Get-Process CargoPets -ErrorAction SilentlyContinue) {
  throw 'Use a Windows account without a running CargoPets process.'
}
$previousStartup = Get-ItemPropertyValue $runEntry -Name CargoPets -ErrorAction SilentlyContinue

function Test-Launch([string] $LaunchPath) {
  $process = Start-Process -FilePath $LaunchPath -WorkingDirectory (Split-Path $LaunchPath) -PassThru
  try {
    if (!$process.WaitForInputIdle(15000)) { throw "CargoPets did not start from $LaunchPath." }
    $process.Refresh()
    if ($process.MainWindowTitle -cne 'CargoPets') { throw "CargoPets did not open its settings window from $LaunchPath." }
  } finally {
    if (!$process.HasExited) { $process.Kill() }
    $process.WaitForExit()
    $process.Dispose()
  }
}

$expanded = Join-Path $workspace 'portable archive'
Expand-Archive -LiteralPath $PortableZip -DestinationPath $expanded
$portableExe = Join-Path $expanded 'CargoPets.exe'
$files = @(Get-ChildItem -LiteralPath $expanded -Force | Sort-Object Name | ForEach-Object Name)
if (($files -join ',') -cne 'CargoPets.exe,LICENSE') { throw 'The portable ZIP contains unexpected files.' }
$expected = (Get-FileHash $portableExe).Hash
$version = (Get-Item -LiteralPath $portableExe).VersionInfo.ProductVersion.Trim()
Test-Launch $portableExe
if ((Test-Path $registration) -or (Test-Path $shortcut) -or (Test-Path $startMenu) -or
    (Get-ItemPropertyValue $runEntry -Name CargoPets -ErrorAction SilentlyContinue) -cne $previousStartup) {
  throw 'Running the portable archive added Windows installation or startup entries.'
}

Write-Output 'Portable launch passed without creating an installation entry or shortcut.'

$previousPreferences = Test-Path $preferences
$previousVariant = Get-ItemPropertyValue $preferences -Name IconVariant -ErrorAction SilentlyContinue
$previousLanguage = Get-ItemPropertyValue $preferences -Name Language -ErrorAction SilentlyContinue
try {
  if (!(Test-Path $preferences)) { New-Item -Path $preferences | Out-Null }
  Remove-ItemProperty $preferences -Name Language -ErrorAction SilentlyContinue
  $shell = New-Object -ComObject WScript.Shell
  foreach ($variant in 0, 1) {
    $color = @('amber', 'purple')[$variant]
    New-ItemProperty -Path $preferences -Name IconVariant -Value $variant -PropertyType DWord -Force | Out-Null
    $installArguments = $arguments + '/LANG=japanese'
    if ($variant -eq 1) {
      Set-Content -LiteralPath $binary -Value 'Previous installation'
      $installArguments = $quiet + "/DIR=`"$redirected`"" + '/LANG=french'
    }
    $setup = Start-Process -WindowStyle Hidden $SetupPath -ArgumentList ($installArguments + '/TASKS=desktopicon,startmenuicon') -Wait -PassThru
    if ($setup.ExitCode -ne 0) { throw "Setup failed ($($setup.ExitCode))." }
    if ((Get-ItemPropertyValue $preferences -Name Language) -ne 6) {
      throw 'Setup did not set Japanese on first install or failed to preserve it on update.'
    }
    if (Test-Path -LiteralPath $redirected) { throw 'Setup moved the existing installation.' }
    if ((Get-FileHash $binary).Hash -ne $expected) { throw 'Installed executable does not match the build.' }
    $entry = Get-ItemProperty -LiteralPath $registration
    if ($entry.DisplayName -cne 'CargoPets' -or $entry.DisplayVersion -cne $version -or
        $entry.InstallLocation.TrimEnd('\') -ne $installed -or
        $entry.NoRemove -eq 1 -or !$entry.UninstallString) {
      throw 'Windows Apps is missing the expected CargoPets entry.'
    }
    $icon = Join-Path $installed 'CargoPets.ico'
    if ((Get-FileHash $icon).Hash -ne (Get-FileHash (Join-Path $PSScriptRoot "../assets/brand/cargopets-$color.ico")).Hash) { throw 'Setup installed the wrong icon.' }
    foreach ($path in $shortcut, $startMenu) {
      $link = $shell.CreateShortcut((Get-Item -LiteralPath $path).FullName)
      if ($link.TargetPath -ne $binary -or $link.IconLocation -ne "$icon,0") { throw 'The shortcut points to the wrong executable or icon.' }
    }
  }
  Test-Launch $startMenu
  $portable = (New-Item -ItemType Directory (Join-Path $workspace 'portable update')).FullName
  $portableBinary = Join-Path $portable 'CargoPets.exe'
  Set-Content -LiteralPath $portableBinary -Value 'Previous portable version'
  $setup = Start-Process -WindowStyle Hidden $SetupPath -ArgumentList ($quiet + '/CARGOPETSUPDATE=1' + '/LANG=english' + "/DIR=`"$portable`"") -Wait -PassThru
  if ($setup.ExitCode -ne 0 -or (Get-FileHash $portableBinary).Hash -ne $expected) { throw 'Portable update failed.' }
  if ((Get-ChildItem -LiteralPath $portable -Force).Count -ne 1) { throw 'Portable update installed additional files.' }
  if ((Get-ItemPropertyValue $preferences -Name Language) -ne 6) { throw 'Portable update changed the selected language.' }
  foreach ($path in $shortcut, $startMenu) {
    if ($shell.CreateShortcut($path).TargetPath -ne $binary) { throw 'Portable update changed the registered installation shortcuts.' }
  }
  if ((Get-ItemPropertyValue -LiteralPath $registration -Name InstallLocation).TrimEnd('\') -ne $installed) {
    throw 'Portable update changed the registered installation.'
  }
  foreach ($attempt in 1..2) {
    $uninstaller = Get-Item -LiteralPath (Join-Path $installed 'unins000.exe')
    $remove = Start-Process -WindowStyle Hidden $uninstaller.FullName -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    if ($remove.ExitCode -ne 0 -or (Test-Path $registration) -or (Test-Path $binary) -or
        (Test-Path $shortcut) -or (Test-Path $startMenu)) { throw 'Uninstall failed.' }
    if ($attempt -eq 1) {
      $setup = Start-Process -WindowStyle Hidden $SetupPath -ArgumentList ($arguments + '/MERGETASKS=!desktopicon,!startmenuicon') -Wait -PassThru
      if ($setup.ExitCode -ne 0 -or !(Test-Path $binary) -or (Test-Path $shortcut) -or (Test-Path $startMenu)) { throw 'Installation without shortcuts failed.' }
    }
  }
  if ((Get-ItemPropertyValue $runEntry -Name CargoPets -ErrorAction SilentlyContinue) -cne $previousStartup) {
    throw 'The verification changed the startup entry for a separate CargoPets copy.'
  }
  Write-Output 'Setup registration, shortcut launch, language selection, both updates and uninstallation passed.'
} finally {
  $uninstallerPath = Join-Path $installed 'unins000.exe'
  if ((Test-Path -LiteralPath $uninstallerPath) -and (Test-Path -LiteralPath $registration)) {
    Start-Process -WindowStyle Hidden $uninstallerPath -ArgumentList $quiet -Wait
  }
  if ($null -ne $previousVariant) {
    New-ItemProperty $preferences -Name IconVariant -Value $previousVariant -PropertyType DWord -Force | Out-Null
  } elseif (Test-Path $preferences) {
    Remove-ItemProperty $preferences -Name IconVariant -ErrorAction SilentlyContinue
  }
  if ($null -ne $previousLanguage) {
    New-ItemProperty $preferences -Name Language -Value $previousLanguage -PropertyType DWord -Force | Out-Null
  } elseif (Test-Path $preferences) {
    Remove-ItemProperty $preferences -Name Language -ErrorAction SilentlyContinue
  }
  if (!$previousPreferences -and (Test-Path $preferences) -and !(Get-Item $preferences).Property) {
    Remove-Item -LiteralPath $preferences
  }
}
