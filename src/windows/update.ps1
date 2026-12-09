$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)

$repository = 'Koynovigor/CargoPets'
$assetName = 'CargoPets-Setup-x64.exe'
$setupPath = $env:CARGOPETS_UPDATE_FILE
$tag = $env:CARGOPETS_UPDATE_TAG

function Confirm-Installer {
    $file = Get-Item -LiteralPath $setupPath
    if ($file.Length -ne [long]$env:CARGOPETS_UPDATE_SIZE -or
        ([string]$file.VersionInfo.ProductVersion).Trim() -cne $tag.Substring(1)) {
        throw $env:CARGOPETS_UPDATE_INTEGRITY_ERROR
    }
    $hash = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = $file.OpenRead()
        try {
            $actual = [BitConverter]::ToString($hash.ComputeHash($stream)).Replace('-', '')
            if ($actual -ne $env:CARGOPETS_UPDATE_HASH) { throw $env:CARGOPETS_UPDATE_INTEGRITY_ERROR }
        } finally {
            $stream.Dispose()
        }
    } finally {
        $hash.Dispose()
    }
}

function Remove-Installer {
    try { [IO.File]::Delete($setupPath) } catch {}
    try { [IO.Directory]::Delete([IO.Path]::GetDirectoryName($setupPath)) } catch {}
}

function Show-UpdateError($detail) {
    Add-Type -AssemblyName System.Windows.Forms
    $message = $env:CARGOPETS_UPDATE_INSTALL_ERROR + [Environment]::NewLine + $detail
    [void][Windows.Forms.MessageBox]::Show($message, $env:CARGOPETS_UPDATE_TITLE, 'OK', 'Error')
}

switch ($env:CARGOPETS_UPDATE_OPERATION) {
    'check' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        try {
            $release = Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 -UserAgent CargoPets `
                -Headers @{ Accept = 'application/vnd.github+json' } `
                -Uri ('https://api.github.com/repos/' + $repository + '/releases/latest')
        } catch {
            if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) { return }
            throw
        }
        $installer = $release.assets | Where-Object { $_.name -ceq $assetName } | Select-Object -First 1
        [Console]::WriteLine([string]$release.tag_name)
        [Console]::WriteLine([string]$installer.digest)
        [Console]::WriteLine([string]$installer.size)
    }
    'download' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        try {
            $url = 'https://github.com/' + $repository + '/releases/download/' + $tag + '/' + $assetName
            Invoke-WebRequest -UseBasicParsing -TimeoutSec 60 -UserAgent CargoPets -Uri $url -OutFile $setupPath
            Confirm-Installer
            $owner = Get-Process -Id ([int]$env:CARGOPETS_UPDATE_PID) -ErrorAction SilentlyContinue
            if (!$owner) { throw $env:CARGOPETS_UPDATE_WAIT_ERROR }
        } catch {
            Remove-Installer
            throw
        }
    }
    'install' {
        $application = $env:CARGOPETS_UPDATE_APP
        $directory = [IO.Path]::GetDirectoryName($application)
        $canRestart = $false
        $failure = $null
        try {
            $previous = Get-Process -Id ([int]$env:CARGOPETS_UPDATE_PID) -ErrorAction SilentlyContinue
            if ($previous -and $previous.Path -eq $application -and !$previous.WaitForExit(30000)) {
                throw $env:CARGOPETS_UPDATE_WAIT_ERROR
            }
            $canRestart = $true
            Confirm-Installer
            $targetDirectory = $directory.TrimEnd('\')
            if ($targetDirectory.EndsWith(':')) { $targetDirectory += '\.' }
            $target = '/DIR="' + $targetDirectory + '"'
            $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/RESTARTEXITCODE=9', '/CARGOPETSUPDATE=1', $target)
            $setup = Start-Process -WindowStyle Hidden -FilePath $setupPath -ArgumentList $arguments -Wait -PassThru
            if ($setup.ExitCode -ne 0) { throw $setup.ExitCode }
            $result = (Get-Item -LiteralPath $application).VersionInfo.ProductVersion
            if ($result.Trim() -cne $tag.Substring(1)) { throw $env:CARGOPETS_UPDATE_INTEGRITY_ERROR }
        } catch {
            $failure = $_.Exception.Message
        } finally {
            Remove-Installer
        }
        if ($canRestart) {
            try {
                Start-Process -FilePath $application -WorkingDirectory $directory
            } catch {
                $failure = $_.Exception.Message
            }
        }
        if ($failure) { Show-UpdateError $failure }
    }
}
