# Opens every film with Windows' own framework, Windows PowerShell 5: plays.ps1 <folder>
param($folder)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
$null = [Windows.Media.Editing.MediaClip, Windows.Media.Editing, ContentType = WindowsRuntime]
$ways = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }
function Await($op, $type) { $t = $ways[0].MakeGenericMethod($type).Invoke($null, @($op)); $null = $t.Wait(60000); $t.Result }
foreach ($f in Get-ChildItem -LiteralPath $folder -Filter *.mp4) {
  $file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($f.FullName)) ([Windows.Storage.StorageFile])
  $clip = Await ([Windows.Media.Editing.MediaClip]::CreateFromFileAsync($file)) ([Windows.Media.Editing.MediaClip])
  $v = $clip.GetVideoEncodingProperties()
  "PLAYS on Windows: $($f.Name), $($v.Subtype) $($v.Width) x $($v.Height), $($v.FrameRate.Numerator)/$($v.FrameRate.Denominator), $($clip.OriginalDuration.TotalSeconds) s"
}
