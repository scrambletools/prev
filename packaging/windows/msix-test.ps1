param([Parameter(Mandatory)] [string] $Package)
$ErrorActionPreference = 'Stop'
$failed = @()

function Test([string] $what, [scriptblock] $body) {
    try {
        & $body
        Write-Host "ok: $what"
    } catch {
        Write-Host "::error::$what`: $_"
        $script:failed += $what
    }
}

$file = Join-Path $env:TEMP 'prev-test.msix'
Copy-Item $Package $file -Force
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($file)
$reader = New-Object IO.StreamReader($archive.GetEntry('AppxManifest.xml').Open())
[xml] $manifest = $reader.ReadToEnd()
$reader.Dispose()
$archive.Dispose()
$identity = $manifest.Package.Identity
Write-Host "$($identity.Name) $($identity.Version) for $($identity.ProcessorArchitecture)"

$certificate = New-SelfSignedCertificate -Type Custom -Subject $identity.Publisher -KeyUsage DigitalSignature `
    -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
$public = Join-Path $env:TEMP 'prev-test.cer'
Export-Certificate -Cert $certificate -FilePath $public | Out-Null
Import-Certificate -FilePath $public -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
$signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\signtool.exe' | Select-Object -Last 1
& $signtool.FullName sign /fd SHA256 /sha1 $certificate.Thumbprint $file
if ($LASTEXITCODE -ne 0) { throw 'signtool failed' }

Add-AppxPackage -Path $file
$installed = Get-AppxPackage -Name $identity.Name
if (-not $installed) { throw 'The package is not installed' }
$id = "$($installed.PackageFamilyName)!prev"
Write-Host "Installed as $($installed.PackageFullName)"
$alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\prev.exe'
function Invoke-Prev([string] $program, [string] $arguments, [string] $say, [string] $until) {
    $start = New-Object Diagnostics.ProcessStartInfo $program, $arguments
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $process = [Diagnostics.Process]::Start($start)
    if ($say) {
        $process.StandardInput.WriteLine($say)
        $process.StandardInput.Flush()
    }
    $line = $process.StandardOutput.ReadLineAsync()
    $answer = if ($line.Wait(40000)) { "$($line.Result)" } else { '(nothing in 40 seconds)' }
    $process.StandardInput.Close()
    if (-not $process.WaitForExit(10000)) {
        $process.Kill()
        $answer += ' (did not exit)'
    }
    Write-Host "  $arguments`: $answer"
    if ($answer -notmatch $until) { throw "answered: $answer" }
}

$version = '^prev \d.* from the Microsoft Store$'
$hello = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}'
Test 'prev knows it is packaged' { Invoke-Prev (Join-Path $installed.InstallLocation 'prev.exe') '--version' '' $version }
Test 'prev carries the license texts' {
    foreach ($file in 'LICENSE', 'THIRD-PARTY.md', 'THIRD-PARTY-LICENSES.txt', 'PDFIUM-LICENSES.txt') {
        if (-not (Test-Path (Join-Path $installed.InstallLocation $file))) { throw "no $file" }
    }
}
Test 'prev runs by its name' { Invoke-Prev $alias '--version' '' $version }
Test 'prev --mcp answers an agent' { Invoke-Prev $alias '--mcp' $hello '"serverInfo".*\}$' }

Add-Type -Namespace Shell -Name Assoc -MemberDefinition @'
[DllImport("shlwapi.dll", CharSet = CharSet.Unicode)]
public static extern int AssocQueryStringW(int flags, int what, string type, string verb, System.Text.StringBuilder text, ref uint length);
'@
Test 'Windows opens .qoi with prev' {
    $text = New-Object Text.StringBuilder 1024
    $length = [uint32] 1024
    $assocAppId = 21
    $result = [Shell.Assoc]::AssocQueryStringW(0, $assocAppId, '.qoi', 'open', $text, [ref] $length)
    if ("$text" -ne $id) { throw ('"{0}" (0x{1:X8}), not {2}' -f $text, $result, $id) }
}

function Wait-Window([string] $title) {
    foreach ($try in 1..30) {
        $running = @(Get-Process prev -ErrorAction SilentlyContinue)
        if ($running | Where-Object MainWindowTitle -like $title) { return }
        Start-Sleep 1
    }
    throw "no window $title; running: $(($running | ForEach-Object { "$($_.Id) '$($_.MainWindowTitle)'" }) -join ', ')"
}
Test 'prev opens from the Start menu' {
    Get-Process prev -ErrorAction SilentlyContinue | Stop-Process -Force -PassThru | Wait-Process
    Start-Process "shell:AppsFolder\$id"
    Wait-Window '*prev*'
}
Test 'prev opens a file' {
    $picture = Join-Path $env:TEMP 'opened.qoi'
    $onePixel = 0x71, 0x6F, 0x69, 0x66, 0, 0, 0, 1, 0, 0, 0, 1, 4, 0, 0xFE, 128, 128, 128, 0, 0, 0, 0, 0, 0, 0, 1
    [IO.File]::WriteAllBytes($picture, [byte[]] $onePixel)
    Start-Process $picture
    Wait-Window '*opened.qoi*'
}

$data = Join-Path $env:LOCALAPPDATA "Packages\$($installed.PackageFamilyName)\LocalCache"
Get-ChildItem $data -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  kept: $($_.FullName.Substring($data.Length))" }

Test 'prev uninstalls' {
    Get-Process prev -ErrorAction SilentlyContinue | Stop-Process -Force
    Remove-AppxPackage -Package $installed.PackageFullName
    if (Get-AppxPackage -Name $identity.Name) { throw 'the package is left' }
    if (Test-Path $alias) { throw "$alias is left" }
}
if ($failed) { throw "$($failed.Count) checks failed: $($failed -join '; ')" }
