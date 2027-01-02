# Opens the app that build-windows.sh made as a user would, on a Windows with
# none of the tools that built it, and keeps a picture of the screen.
$ErrorActionPreference = 'Stop'
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
Remove-Item Env:MSYSTEM*, Env:MINGW* -ErrorAction SilentlyContinue
$app = Resolve-Path target\windows-app\rangee
$shown = New-Item -ItemType Directory -Force target\shown

# What it says of a wrong word, as to an assistant that started it.
$said = & "$app\bin\rangee.exe" --no-such-word x 2>&1 | Out-String
if ($said -notmatch 'Usage: rangee') { throw "it does not speak: $said" }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Keep-Screen($name) {
    Start-Sleep 20
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save("$shown\$name.png")
    $open = Get-Process rangee -ErrorAction SilentlyContinue
    if (-not $open) { throw "${name}: it did not stay open" }
    $open | Stop-Process
    $open | Wait-Process
}

Start-Process "$app\rangee.exe"
Keep-Screen 'first-time'

# Again without the small program that starts it, to keep what it writes.
Start-Process "$app\bin\rangee.exe" '--go settings' -RedirectStandardError "$shown\said.txt"
Keep-Screen 'settings'
Get-Content "$shown\said.txt"

# The wrong word above ended with an error, which PowerShell would end with.
exit 0
