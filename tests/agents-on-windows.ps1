# Installs real agents on a Windows machine that is thrown away afterwards, and shows that the editor finds and starts
# them. Only for a machine of GitHub, see editor.yml: it installs programs and changes the search path of the person.
# Nobody is signed in there and no model gets a message.
#   tests/agents-on-windows.ps1 [-Apps]
# -Apps installs the apps of Codex and Antigravity too, a gigabyte.
param([switch]$Apps)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Only for a machine of GitHub.' }
Set-Location "$PSScriptRoot/../editor"

function Find($what, $wanted) {
	"--- $what"
	$env:BONEKIT_WANTED = $wanted
	cargo test --locked --lib -- --ignored --exact --nocapture agents::tests::finds_what_is_really_installed
	if ($LASTEXITCODE) { throw "$what`: it is not found, or does not start" }
}
# The model is a stand-in on this machine: Codex asks before a change, makes it, and is never told that it can only read.
function Change-With($what, $codex) {
	"--- $what changes a file"
	$env:BONEKIT_CODEX = $codex
	cargo test --locked --lib -- --ignored --exact --nocapture codex::tests::codex_itself_changes_a_file
	if ($LASTEXITCODE) { throw "$what`: it does not change a file" }
}
# The settings hold a server of the person, and the program must not speak to it.
function Stays-Out($what, $agent) {
	"--- servers of the person with $what"
	$env:BONEKIT_AGENT = $agent
	cargo test --locked --lib -- --ignored --exact --nocapture acp::tests::servers_of_the_person_stay_out
	if ($LASTEXITCODE) { throw "$what`: a server of the person is there, or it does not talk" }
}
function Get-File($from, $to) {
	curl.exe -fsSL --retry 3 -o $to $from
	if ($LASTEXITCODE) { throw "$from cannot be read" }
}

# In a folder with a space and a letter that is not in ASCII. The search path is changed as an installer does it, so this
# process and the editor in it do not know it yet.
$tools = "$env:RUNNER_TEMP\my é tools"
npm install -g --prefix $tools --no-audit --no-fund '@openai/codex@0.180.0'
if ($LASTEXITCODE) { throw 'npm failed' }
& "$tools\codex.cmd" --version
$before = [Environment]::GetEnvironmentVariable('Path', 'User')
[Environment]::SetEnvironmentVariable('Path', "$tools;$before", 'User')
Find 'Codex from npm, a .cmd' 'codex=my é tools\codex.cmd'
[Environment]::SetEnvironmentVariable('Path', $before, 'User')
Change-With 'Codex from npm' "$tools\codex.cmd"
foreach ($one in @('opencode-ai@1.19.6', 'opencode'), @('@opencode/cli@2.6.7', 'opencode'), @('@agentclientprotocol/codex-acp@2.18.0', 'codex-acp')) {
	$place = "$env:RUNNER_TEMP\my é $($one[0] -replace '[@/]', ' ')"
	npm install -g --prefix $place --no-audit --no-fund $one[0]
	if ($LASTEXITCODE) { throw 'npm failed' }
	Stays-Out $one[0] "$place\$($one[1]).cmd"
}
if (-not $Apps) { return }

# OpenAI gives the package to companies without the Store: https://learn.chatgpt.com/docs/enterprise/windows-deployment
Get-File https://persistent.oaistatic.com/codex-app-prod/releases/26.1218.6710.0/ChatGPT-x64.msix "$env:RUNNER_TEMP\ChatGPT.msix"
Add-AppxPackage "$env:RUNNER_TEMP\ChatGPT.msix"
$app = Get-AppxPackage OpenAI.Codex
& "$($app.InstallLocation)\app\resources\codex.exe" --version
Find 'Codex in the package of its app' 'codex=WindowsApps\OpenAI.Codex_'
# The copy that the app makes on other computers. This one lets everybody start the program in the package, so the app
# makes none here and it is made by hand, with the program of the app.
$copy = "$env:LOCALAPPDATA\OpenAI\Codex\bin\0123456789abcdef"
New-Item -ItemType Directory $copy, "$env:LOCALAPPDATA\OpenAI\Codex\bin\.staging-1-x" | Out-Null
Copy-Item "$($app.InstallLocation)\app\resources\*.exe" $copy
Remove-AppxPackage $app.PackageFullName
& "$copy\codex.exe" --version
Find 'the copy that the app of Codex makes' 'codex=OpenAI\Codex\bin\0123456789abcdef'
Change-With 'Codex of the app' "$copy\codex.exe"
Remove-Item -Recurse "$env:LOCALAPPDATA\OpenAI\Codex\bin"

# The lines that the editor shows, from here on.
powershell -ExecutionPolicy ByPass -c 'irm https://chatgpt.com/codex/install.ps1 | iex'
Find 'Codex from the installer of OpenAI' 'codex=Programs\OpenAI\Codex\bin\codex.exe'

Get-File https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.1-4643048328658944/windows-x64/Antigravity-x64.exe "$env:RUNNER_TEMP\Antigravity.exe"
Start-Process "$env:RUNNER_TEMP\Antigravity.exe" /S -Wait
Find 'only the app of Antigravity' 'antigravity=app'
powershell -c 'irm https://antigravity.google/cli/install.ps1 | iex'
& "$env:LOCALAPPDATA\agy\bin\agy.exe" --version
Find 'Antigravity' 'antigravity=agy\bin\agy.exe'
