# B44. Portable Windows launcher. No global services, scheduled tasks, or changes to the user's profile.
param(
    [ValidateSet("Start", "Servers", "Status", "Stop", "Restart", "Check")][string]$Action = "Start",
    [ValidateSet("hugo", "innk")][string]$Target
)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$runtime = Join-Path $root "run"
[IO.Directory]::CreateDirectory($runtime) | Out-Null
$engines = @("hugo", "innk")
# B70. A restart must specify one of the launcher's own processes.
$selected = $engines
if ($Action -in @("Restart", "Check")) {
    if (!$Target) { throw "Select one server with -Target hugo or innk." }
    $selected = @($Target)
} elseif ($Target) { throw "-Target is only valid with Restart or Check." }

function Find-PreviewProcess([string]$Engine) {
    $record = Join-Path $runtime "$Engine.pid"
    if (!(Test-Path -LiteralPath $record -PathType Leaf)) { return }
    $stamp = (Get-Content -LiteralPath $record -Raw).Trim()
    if ($stamp -notmatch '^(\d+) (\d+)$') { return }
    $server = Get-Process -Id ([int]$Matches[1]) -ErrorAction SilentlyContinue
    if ($server -and $server.Path -eq (Join-Path $root "bin\$Engine.exe") -and
        $server.StartTime.ToFileTimeUtc().ToString() -eq $Matches[2]) {
        return $server
    }
}

function Stop-PreviewProcess([string]$Engine) {
    $server = Find-PreviewProcess $Engine
    if ($server) {
        Stop-Process -InputObject $server
        if (!$server.WaitForExit(7000)) { throw "$Engine is still running." }
        Write-Host "$Engine stopped"
    }
}

function Assert-PreviewPort([int]$Port) {
    $probe = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, $Port)
    try {
        $probe.ExclusiveAddressUse = $true
        $probe.Start()
    } catch {
        throw "127.0.0.1:$Port is already in use. No other server was stopped."
    } finally { $probe.Stop() }
}

function Wait-PreviewPage($Server, [string]$Url, [string]$Engine) {
    $deadline = [DateTime]::UtcNow.AddSeconds(18)
    while (!$Server.HasExited -and [DateTime]::UtcNow -lt $deadline) {
        try {
            $request = [Net.HttpWebRequest]::Create($Url)
            $request.Timeout = 1500
            $request.KeepAlive = $false
            $request.Proxy = $null
            $request.AllowAutoRedirect = $false
            $response = $request.GetResponse()
            try { if ([int]$response.StatusCode -eq 200 -and !$Server.HasExited) { return } }
            finally { $response.Close() }
        } catch [Net.WebException] {
            if ($_.Exception.Response) { $_.Exception.Response.Close() }
        }
        Start-Sleep -Milliseconds 160
    }
    throw "Cannot open $Url. See $runtime\$Engine.log and $runtime\$Engine.err"
}

function Start-PreviewProcess([string]$Engine, [string[]]$Parameters) {
    $server = Start-Process -FilePath (Join-Path $root "bin\$Engine.exe") -ArgumentList $Parameters `
        -WorkingDirectory (Join-Path $root $Engine) -WindowStyle Hidden -PassThru `
        -RedirectStandardOutput (Join-Path $runtime "$Engine.log") -RedirectStandardError (Join-Path $runtime "$Engine.err")
    try {
        $stamp = "$($server.Id) $($server.StartTime.ToFileTimeUtc())"
        [IO.File]::WriteAllText((Join-Path $runtime "$Engine.pid"), $stamp)
    } catch {
        if (!$server.HasExited) { Stop-Process -InputObject $server }
        throw
    }
    return $server
}

$lock = [IO.File]::Open((Join-Path $runtime "servers.lock"), "OpenOrCreate", "ReadWrite", "None")
$started = @()
$restore = @{}
$originalCache = $env:HUGO_CACHEDIR
try {
    if ($Action -eq "Stop") {
        foreach ($engine in $engines) { Stop-PreviewProcess $engine }
        Write-Host "The editor and local files are unchanged."
        return
    }
    $manifest = Get-Content -LiteralPath (Join-Path $root "INN.local.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    $ports = @{}
    foreach ($item in $manifest.sites) {
        $key = $item.id
        $port = [int]$item.port
        $config = if ($key -eq "hugo") { "hugo.toml" } else { "config.toml" }
        if ($key -notin $engines -or $item.root -ne $key -or $item.config -ne $config -or
            $ports.ContainsKey($key) -or $port -lt 1 -or $port -gt 65535 -or $port -in $ports.Values) {
            throw "Check INN.local.json. Expected two separate local sites."
        }
        $ports[$key] = $port
    }
    if ($ports.Count -ne 2) { throw "INN.local.json must include Hugo and innk." }
    $innk = Get-Content -LiteralPath (Join-Path $root "innk\config.toml") -Encoding UTF8 -Raw
    if ($innk -notmatch '(?m)^listen\s*=\s*"127\.0\.0\.1:(\d+)"\s*$' -or [int]$Matches[1] -ne $ports.innk -or
        $innk -notmatch '(?m)^management_port\s*=\s*(\d+)\s*$') {
        throw "Check the loopback listen address and management_port in innk\config.toml."
    }
    $admin = [int]$Matches[1]
    if ($admin -in $ports.Values -or $admin -lt 1 -or $admin -gt 65535) { throw "Invalid management_port." }
    foreach ($engine in $selected) {
        $server = Find-PreviewProcess $engine
        if ($Action -eq "Check") {
            if (!$server) { throw "$engine is stopped." }
            Wait-PreviewPage $server "http://127.0.0.1:$($ports[$engine])/" $engine
            Write-Host "$engine running PID $($server.Id)"
            return
        }
        if ($Action -eq "Status") {
            $state = if ($server) { "PID $($server.Id)" } else { "stopped" }
            Write-Host "$engine http://127.0.0.1:$($ports[$engine])/  $state"
        } elseif (!$server) {
            Assert-PreviewPort $ports[$engine]
            if ($engine -eq "innk") { Assert-PreviewPort $admin }
        }
    }
    if ($Action -eq "Status") { return }
    foreach ($variable in Get-ChildItem Env:) {
        if ($variable.Name -match '^(BLOG_|HUGO_)') {
            $restore[$variable.Name] = $variable.Value
            [Environment]::SetEnvironmentVariable($variable.Name, $null, "Process")
        }
    }
    $env:HUGO_CACHEDIR = Join-Path $runtime "hugo-cache"
    foreach ($engine in $selected) {
        if ($Action -eq "Restart") {
            $binary = Join-Path $root "bin\$engine.exe"
            $check = if ($engine -eq "innk") { @("check", "--config", "config.toml") } else { @("--renderToMemory", "--noBuildLock") }
            $checkProc = Start-Process -FilePath $binary -ArgumentList $check -WindowStyle Hidden -PassThru `
                -WorkingDirectory (Join-Path $root $engine) -RedirectStandardOutput (Join-Path $runtime "$engine.check.log") `
                -RedirectStandardError (Join-Path $runtime "$engine.check.err")
            # Keep the handle available for ExitCode in Windows PowerShell 5.1.
            $null = $checkProc.Handle
            if (!$checkProc.WaitForExit(20000)) {
                Stop-Process -InputObject $checkProc
                throw "Site validation timed out."
            }
            if ($checkProc.ExitCode -ne 0) { throw "$engine validation failed. Check run/$engine.check.err." }
            Stop-PreviewProcess $engine
        }
        $url = "http://127.0.0.1:$($ports[$engine])/"
        $server = Find-PreviewProcess $engine
        if (!$server) {
            $params = if ($engine -eq "hugo") {
                @("server", "--config", "hugo.toml", "--bind", "127.0.0.1", "--port", $ports.hugo,
                    "--baseURL", $url, "--renderToMemory", "--noHTTPCache", "--disableFastRender")
            } else { @("serve", "--config", "config.toml") }
            $server = Start-PreviewProcess $engine $params
            $started += $engine
        }
        Wait-PreviewPage $server $url $engine
        Write-Host "$engine  $url  PID $($server.Id)"
    }
    Write-Host "innk admin  http://127.0.0.1:$admin/"
    if ($Action -eq "Start") {
        $editor = Join-Path $root "INN.local.exe"
        $current = Get-Process -Name "INN.local" -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $editor }
        if (!$current) {
            # This is the interactive editor window. Only the server windows run hidden.
            Start-Process -FilePath $editor -WorkingDirectory $root
        } else {
            Write-Host "INN is already open."
        }
    }
} catch {
    foreach ($engine in $started) { Stop-PreviewProcess $engine }
    throw
} finally {
    $env:HUGO_CACHEDIR = $originalCache
    foreach ($name in $restore.Keys) { [Environment]::SetEnvironmentVariable($name, $restore[$name], "Process") }
    $lock.Dispose()
}
