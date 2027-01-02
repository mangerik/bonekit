param($program, $name)
$ErrorActionPreference = 'Stop'
& $program --version; if ($LASTEXITCODE) { throw 'it does not start' }
& $program new "$env:RUNNER_TEMP\$name-hero"; if ($LASTEXITCODE) { throw 'new' }
& $program build "$env:RUNNER_TEMP\$name-hero" characters/kirana -o "$env:RUNNER_TEMP\$name-out"; if ($LASTEXITCODE) { throw 'build' }
$ours = (Get-FileHash "$env:RUNNER_TEMP\$name-out\kirana.bonekit").Hash
if ($ours -ne (Get-FileHash godot/characters/kirana.bonekit).Hash) { throw 'Kirana has other bytes than in the repository' }
"Kirana is byte for byte the one of the repository: $ours"
