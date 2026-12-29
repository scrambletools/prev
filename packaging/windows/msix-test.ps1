# Installs prev's Microsoft Store package and checks that it works as the
# Store will install it: it starts, knows it is packaged, answers to
# "prev" in a terminal, opens files, and uninstalls. Run on a machine that
# is thrown away, by .github/workflows/install-test.yml:
#
#   msix-test.ps1 -Package prev-3.0.0-x64.msix
#
# The Store signs the package when it is submitted. Here a copy is signed
# with a certificate made for the test, which this machine then trusts.
param([Parameter(Mandatory)] [string] $Package)
$ErrorActionPreference = 'Stop'

$file = Join-Path $env:TEMP 'prev-test.msix'
Copy-Item $Package $file -Force
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($file)
$reader = New-Object IO.StreamReader($archive.GetEntry('AppxManifest.xml').Open())
[xml] $manifest = $reader.ReadToEnd()
$reader.Dispose(); $archive.Dispose()
$identity = $manifest.Package.Identity
Write-Host "$($identity.Name) $($identity.Version) for $($identity.ProcessorArchitecture)"

$certificate = New-SelfSignedCertificate -Type Custom -Subject $identity.Publisher -KeyUsage DigitalSignature `
    -CertStoreLocation Cert:\CurrentUser\My -TextExtension '2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'
$public = Join-Path $env:TEMP 'prev-test.cer'
Export-Certificate $certificate -FilePath $public | Out-Null
Import-Certificate $public -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
$signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\signtool.exe' | Select-Object -Last 1
& $signtool sign /fd SHA256 /sha1 $certificate.Thumbprint $file
if ($LASTEXITCODE -ne 0) { throw 'signtool failed' }

Add-AppxPackage $file
$installed = Get-AppxPackage $identity.Name
if (-not $installed) { throw 'The package is not installed' }
$id = "$($installed.PackageFamilyName)!prev"
Write-Host "Installed as $($installed.PackageFullName)"

# The name in a terminal, which also tells that prev knows it is packaged.
$alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\prev.exe'
$out = Join-Path $env:TEMP 'version.txt'
cmd /c "`"$alias`" --version > `"$out`""
if ($LASTEXITCODE -ne 0) { throw "prev --version exited with $LASTEXITCODE" }
$version = (Get-Content -Raw $out).Trim()
Write-Host $version
if ($version -notmatch '^prev \d.* from the Microsoft Store$') { throw 'prev does not know it is packaged' }

# Agents start the MCP server by the same name, and talk to it on its
# standard input and output.
$ask = Join-Path $env:TEMP 'initialize.json'
$hello = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}'
[IO.File]::WriteAllText($ask, "$hello`n")
cmd /c "`"$alias`" --mcp < `"$ask`" > `"$out`""
$answer = Get-Content -Raw $out
if ($answer -notmatch '"serverInfo"') { throw "prev --mcp answered: $answer" }
Write-Host 'prev --mcp answers'

# Windows knows prev for a file type that nothing else here opens, by the
# id the settings count default apps with.
Add-Type -Namespace Shell -Name Assoc -MemberDefinition @'
[DllImport("shlwapi.dll", CharSet = CharSet.Unicode)]
public static extern int AssocQueryStringW(int flags, int what, string type, string verb, System.Text.StringBuilder text, ref uint length);
'@
$text = New-Object Text.StringBuilder 1024
$length = [uint32] 1024
$result = [Shell.Assoc]::AssocQueryStringW(0, 21, '.qoi', 'open', $text, [ref] $length)
Write-Host ('.qoi opens with "{0}" (0x{1:X8})' -f $text, $result)
if ("$text" -ne $id) { throw "Windows does not open .qoi with $id" }

# From the Start menu, then a file from Explorer, which goes to the prev
# that runs.
function Wait-Window([string] $title) {
    foreach ($try in 1..30) {
        $running = @(Get-Process prev -ErrorAction SilentlyContinue)
        if ($running | Where-Object MainWindowTitle -like $title) { return }
        Start-Sleep 1
    }
    $running | Format-Table Id, Path, MainWindowTitle | Out-String | Write-Host
    throw "No window of prev's is called $title"
}
Start-Process "shell:AppsFolder\$id"
Wait-Window '*prev*'
Write-Host 'prev opens from the Start menu'
$picture = Join-Path $env:TEMP 'opened.qoi'
# One gray pixel.
[IO.File]::WriteAllBytes($picture, [byte[]] (0x71, 0x6F, 0x69, 0x66, 0, 0, 0, 1, 0, 0, 0, 1, 4, 0, 0xFE, 128, 128, 128, 0, 0, 0, 0, 0, 0, 0, 1))
Invoke-Item $picture
Wait-Window '*opened.qoi*'
Write-Host 'prev opens a file'

# New files under AppData go to the package's folder.
$data = Join-Path $env:LOCALAPPDATA "Packages\$($installed.PackageFamilyName)\LocalCache"
Get-ChildItem $data -Recurse -File | ForEach-Object { Write-Host "  kept: $($_.FullName.Substring($data.Length))" }

Get-Process prev -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-AppxPackage $installed.PackageFullName
if (Get-AppxPackage $identity.Name) { throw 'Uninstalling left the package' }
if (Test-Path $alias) { throw "Uninstalling left $alias" }
Write-Host "$(Split-Path -Leaf $Package) installs, starts, opens files and uninstalls"
