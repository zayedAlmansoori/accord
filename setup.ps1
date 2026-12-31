[CmdletBinding()]
param(
    [switch]$InstallMissing,
    [switch]$DemoOnly,
    [string]$DataDir = (Join-Path $env:LOCALAPPDATA 'AccordAlpha')
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}
function Install-Tool([string]$Id, [string]$Hint, [string[]]$Extra = @()) {
    if (!$InstallMissing -or !(Get-Command winget.exe -ErrorAction SilentlyContinue)) {
        throw "Missing $Id. $Hint Then run setup again."
    }
    Write-Host "Installing $Id with WinGet. Review any installer prompts."
    Invoke-Checked winget.exe (@('install','--exact','--id',$Id,'--source','winget') + $Extra)
    $env:Path += ';' + [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
}
function Find-Python312 {
    foreach ($candidate in @('py.exe','python.exe',"$env:LOCALAPPDATA\Programs\Python\Python312\python.exe")) {
        $command = Get-Command $candidate -ErrorAction SilentlyContinue
        if (!$command -or $command.Source -like '*\WindowsApps\*') { continue }
        $flags = @()
        if ($candidate -eq 'py.exe') { $flags += '-3.12' }
        $ErrorActionPreference = 'Continue'
        $path = & $command.Source @flags -c 'import sys; print(sys.executable) if sys.version_info[:2]==(3,12) else None' 2>$null
        $ErrorActionPreference = 'Stop'
        if ($LASTEXITCODE -eq 0 -and $path) { return $path }
    }
}
function Write-NewConfig($Path, $Body) {
    if (Test-Path -LiteralPath $Path) { Write-Host "Keeping $Path"; return }
    $Body | ConvertTo-Json -Depth 8 | Out-File -LiteralPath $Path -Encoding utf8 -NoClobber
}
function Find-Client($Name) {
    $app = Get-Command "$Name.exe" -ErrorAction SilentlyContinue
    if ($app) { return $app.Source }
    return ''
}

Push-Location $PSScriptRoot
try {
    $DataDir = [IO.Path]::GetFullPath($DataDir)
    if (($DataDir+'\').StartsWith(($PSScriptRoot+'\'),[StringComparison]::OrdinalIgnoreCase)) {
        throw 'Choose a private data directory outside the repository.'
    }
    $vs = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $cpp = (Test-Path $vs) -and (& $vs -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
    if (!$cpp -and !(Get-Command cl.exe -ErrorAction SilentlyContinue)) {
        Install-Tool 'Microsoft.VisualStudio.2022.BuildTools' 'Install Desktop development with C++ and Windows SDK.' @('--override','--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
    }
    if (!(Get-Command cargo.exe -ErrorAction SilentlyContinue)) {
        Install-Tool 'Rustlang.Rustup' 'Install stable Rust from https://rustup.rs.'
    }
    Write-Host 'Testing a local message and binary transfer...'
    Invoke-Checked cargo.exe @('run','--locked','-p','accord-protocol','--example','channel')
    if ($DemoOnly) { return }

    $base = Find-Python312
    if (!$base) {
        Install-Tool 'Python.Python.3.12' 'Install Python 3.12 from python.org.'
        $base = Find-Python312
    }
    if (!$base) { throw 'Reopen your terminal and run setup again to detect Python 3.12.' }
    $venv = Join-Path $DataDir 'venv'
    $python = Join-Path $venv 'Scripts\python.exe'
    if (!(Test-Path $python)) { Invoke-Checked $base @('-m','venv',$venv) }
    Invoke-Checked $python @('-m','pip','install','--disable-pip-version-check','-q','-r','harness/requirements.txt')
    $target = Join-Path $DataDir 'build'
    Invoke-Checked cargo.exe @('build','--locked','--release','--example','accord-dispatch','--target-dir',$target)
    $broker = Join-Path $target 'release\examples\accord-dispatch.exe'
    Invoke-Checked $python @('-B','harness/smoke.py',$broker)
    $state = Join-Path $DataDir 'state'
    New-Item -ItemType Directory -Force -Path $state | Out-Null
    Write-NewConfig (Join-Path $state 'local.json') ([ordered]@{
        python=$python; broker=$broker; windows=(Find-Client codex); claude=(Find-Client claude)
        roster=(Join-Path $state 'roster.json')
    })
    foreach ($role in 'codex','claude','opencode') {
        Write-NewConfig (Join-Path $DataDir "$role.server.json") ([ordered]@{
            command=$python; args=@('-B',(Join-Path $PSScriptRoot 'harness\bridge.py'),$role)
            env=@{ACCORD_HUB_DATA=$state; ACCORD_STUDY_DIR=$state}
        })
    }
    Write-Host "Ready. Local transfer and three MCP roles passed. Settings: $DataDir"
    Write-Host 'No accounts connected. Review harness/README.md before using paid advisors.'
} finally { Pop-Location }
