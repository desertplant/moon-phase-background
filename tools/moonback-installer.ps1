# Windows PowerShell 5.1 / PowerShell 7. Only the download uses PowerShell.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    if (![Environment]::Is64BitOperatingSystem) { throw 'Moonback needs 64-bit Windows.' }
    $digest = '@windows-x86_64@'
    if ($digest.Length -ne 64) { throw 'Windows release unavailable.' }
    $url = 'https://github.com/desertplant/moon-phase-background/releases/download/v@version@/moon-phase-background-@version@-windows-x86_64.tar.gz'
    $temp = Join-Path ([IO.Path]::GetTempPath()) ('moonback-' + [guid]::NewGuid())
    $null = [IO.Directory]::CreateDirectory($temp)
    try {
        Write-Host 'Installing Moonback @version@ for Windows...'
        $file = Join-Path $temp 'app.tar.gz'
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $file
        if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $digest) {
            throw 'Moonback checksum mismatch. Nothing installed.'
        }
        & "$env:SystemRoot\System32\tar.exe" -xzf $file -C $temp
        if ($LASTEXITCODE) { throw 'Could not extract Moonback.' }
        & (Join-Path $temp 'moon-phase-background\moonback.exe') install
        if ($LASTEXITCODE) { throw 'Moonback installation failed.' }
        $bin = Join-Path $env:LOCALAPPDATA 'Moonback'
        if (($env:Path -split ';') -notcontains $bin) { $env:Path += ";$bin" }
        Write-Host 'In this window, just type: moonback'
    } finally { Remove-Item -LiteralPath $temp -Recurse -Force }
}
