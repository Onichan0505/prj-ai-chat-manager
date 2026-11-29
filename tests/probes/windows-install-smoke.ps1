param(
    [Parameter(Mandatory)]
    [string]$ArtifactDirectory
)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP) {
    throw 'Run this install test on a disposable GitHub Actions Windows runner.'
}

$exe = @(Get-ChildItem -LiteralPath $ArtifactDirectory -Filter '*-setup.exe' -Recurse -File)
$msi = @(Get-ChildItem -LiteralPath $ArtifactDirectory -Filter '*.msi' -Recurse -File)
if ($exe.Count -ne 1 -or $msi.Count -ne 1) {
    throw 'One EXE and one MSI are required.'
}

function Invoke-Installer {
    param([string]$Binary, [string]$Arguments)
    $process = Start-Process -FilePath $Binary -ArgumentList $Arguments -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -notin 0, 3010) {
        throw "Installer returned exit code $($process.ExitCode)"
    }
}

function Assert-AppStarts {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw 'The installed app executable is missing.'
    }
    $process = Start-Process -FilePath $Path -WindowStyle Hidden -PassThru
    try {
        Start-Sleep -Seconds 5
        if ($process.HasExited) { throw "The installed app exited with code $($process.ExitCode)" }
    } finally {
        if (-not $process.HasExited) {
            Stop-Process -Id $process.Id
            $process.WaitForExit()
        }
    }
}

$nsisDestination = Join-Path $env:RUNNER_TEMP 'acm-nsis'
$nsisApp = Join-Path $nsisDestination 'ai-chat-manager.exe'
Invoke-Installer $exe[0].FullName "/S /D=$nsisDestination"
try {
    Assert-AppStarts $nsisApp
} finally {
    Invoke-Installer (Join-Path $nsisDestination 'uninstall.exe') '/S'
}
if (Test-Path -LiteralPath $nsisApp) { throw 'The EXE uninstaller left the app executable.' }
Write-Output 'PASS: EXE installer, installed app launch, and uninstall'

$msiDestination = Join-Path $env:RUNNER_TEMP 'acm-msi'
$msiLog = Join-Path $env:RUNNER_TEMP 'acm-msi-install.log'
$msiexec = Join-Path $env:SystemRoot 'System32/msiexec.exe'
Invoke-Installer $msiexec ('/i "{0}" /qn /norestart INSTALLDIR="{1}" /l*v "{2}"' -f $msi[0].FullName, $msiDestination, $msiLog)
$msiApp = $null
try {
    $actualDestination = Select-String -LiteralPath $msiLog -Pattern '^Property\(S\): INSTALLDIR = (.+)$' |
        Select-Object -Last 1
    $locations = @($msiDestination, (Join-Path $env:ProgramFiles 'AI Chat Manager'))
    if ($actualDestination) {
        $locations += $actualDestination.Matches[0].Groups[1].Value.Trim()
    }
    $msiApp = $locations | ForEach-Object {
        Join-Path $_ 'ai-chat-manager.exe'
        Join-Path $_ 'AI Chat Manager.exe'
    } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if (-not $msiApp) {
        Select-String -LiteralPath $msiLog -Pattern 'INSTALLDIR|InstallLocation|File: .*\.exe' |
            Select-Object -Last 15 | ForEach-Object { Write-Output $_.Line }
        throw 'The MSI app was not found in the expected install directories.'
    }
    Assert-AppStarts $msiApp
} finally {
    Invoke-Installer $msiexec ('/x "{0}" /qn /norestart' -f $msi[0].FullName)
}
if (Test-Path -LiteralPath $msiApp) { throw 'The MSI uninstall left the app executable.' }
Write-Output 'PASS: MSI installer, installed app launch, and uninstall'
