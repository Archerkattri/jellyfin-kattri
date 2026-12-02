param(
    [Parameter(Mandatory=$true)][string]$Media,
    [Parameter(Mandatory=$true)][string]$QaDir,
    [string]$Libmpv = '.local/libmpv/shinchiro-20261014/dev/libmpv-2.dll',
    [string]$PlayerDir = '.local/libmpv/shinchiro-20261014/dev',
    [string]$Exe = 'target/debug/jellyfin-kattri.exe',
    [int]$DurationSeconds = 45
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$mediaPath = (Resolve-Path -LiteralPath $Media).Path
$libraryPath = (Resolve-Path -LiteralPath (Join-Path $repo $Libmpv)).Path
$playerPath = (Resolve-Path -LiteralPath (Join-Path $repo $PlayerDir)).Path
$exePath = (Resolve-Path -LiteralPath (Join-Path $repo $Exe)).Path
$qaPath = Join-Path $repo $QaDir
New-Item -ItemType Directory -Force -Path $qaPath | Out-Null
$info = New-Object System.Diagnostics.ProcessStartInfo
$info.FileName = $exePath
$info.Arguments = '"' + $mediaPath + '"'
$info.WorkingDirectory = $repo
$info.UseShellExecute = $false
$info.EnvironmentVariables['PATH'] = "$playerPath;$($env:PATH)"
$info.EnvironmentVariables['KATTRI_DEBUG_DIR'] = $qaPath
$info.EnvironmentVariables['KATTRI_DEBUG_STREAM_ONLY'] = '1'
$process = [System.Diagnostics.Process]::Start($info)
$startedUtc = [DateTime]::UtcNow
Write-Output "host_pid=$($process.Id)"
Write-Output "host_command=$($info.FileName) $($info.Arguments)"
Write-Output "qa_dir=$qaPath"

function Send-Command([string]$Text) {
    $tmp = Join-Path $qaPath 'commands.tmp'
    [IO.File]::WriteAllText($tmp, $Text + "`n")
    if ([IO.File]::Exists((Join-Path $qaPath 'commands.txt'))) {
        [IO.File]::Delete((Join-Path $qaPath 'commands.txt'))
    }
    [IO.File]::Move($tmp, (Join-Path $qaPath 'commands.txt'))
}

function Capture([string]$Name) {
    $video = Join-Path $qaPath 'video-screenshot.png'
    $window = Join-Path $qaPath 'screenshot.png'
    Remove-Item -LiteralPath $video,$window -ErrorAction SilentlyContinue
    Send-Command 'shot'
    $deadline = (Get-Date).AddSeconds(10)
    while (-not (Test-Path -LiteralPath $video) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 40
    }
    if (-not (Test-Path -LiteralPath $video)) { throw "capture timeout: $Name" }
    $target = Join-Path $qaPath "video-screenshot-$Name.png"
    Copy-Item -LiteralPath $video -Destination $target
    Send-Command 'tree'
    Start-Sleep -Milliseconds 100
    if (Test-Path -LiteralPath (Join-Path $qaPath 'ui-tree.txt')) {
        Copy-Item -LiteralPath (Join-Path $qaPath 'ui-tree.txt') -Destination (Join-Path $qaPath "ui-tree-$Name.txt")
    }
    Write-Output "capture=$Name utc=$(([DateTime]::UtcNow.ToString('o'))) elapsed_ms=$((([DateTime]::UtcNow)-$startedUtc).TotalMilliseconds)"
}

try {
    Start-Sleep -Seconds 3
    Capture 'initial-disabled'
    Send-Command 'move 320 300'
    Send-Command 'click 320 300'
    Start-Sleep -Milliseconds 500
    Capture 'subtitles-menu'
    # The first row is Off, the second is the sole embedded PGS track.
    Send-Command 'click 320 410'
    Start-Sleep -Milliseconds 800
    Capture 'enabled-red-playing'
    Send-Command 'key space'
    Start-Sleep -Milliseconds 500
    Capture 'enabled-red-paused'
    Send-Command 'key right'
    Start-Sleep -Milliseconds 1200
    Capture 'enabled-blue-paused-seek'
    Send-Command 'key space'
    Start-Sleep -Milliseconds 500
    Capture 'enabled-blue-playing-seek'
    Send-Command 'key space'
    Start-Sleep -Milliseconds 400
    Send-Command 'move 320 300'
    Send-Command 'click 320 300'
    Start-Sleep -Milliseconds 400
    Capture 'subtitles-menu-off'
    Send-Command 'click 320 410'
    Start-Sleep -Milliseconds 700
    Capture 'disabled-blue-paused'
}
finally {
    if (-not $process.HasExited) {
        $process.CloseMainWindow() | Out-Null
        if (-not $process.WaitForExit(5000)) { $process.Kill() }
    }
    Write-Output "host_exit_code=$($process.ExitCode)"
}
