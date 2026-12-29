param($owner)
[Console]::OutputEncoding=[Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$as=([System.WindowsRuntimeSystemExtensions].GetMethods()|?{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})[0]
function Await($op,$type){$t=$as.MakeGenericMethod($type).Invoke($null,@($op));$null=$t.Wait(5000);$t.Result}
$M=[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime]
$P=[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties,Windows.Media.Control,ContentType=WindowsRuntime]
$mgr=Await ($M::RequestAsync()) $M
while(Get-Process -Id $owner -ErrorAction SilentlyContinue){
 $out='{}'
 try{$s=$mgr.GetCurrentSession()
  if($s){$i=Await ($s.TryGetMediaPropertiesAsync()) $P;$t=$s.GetTimelineProperties();$on="$($s.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing'
   $pos=$t.Position.TotalSeconds;if($on){$pos+=([DateTimeOffset]::Now-$t.LastUpdatedTime).TotalSeconds}
   $out=@{title=$i.Title;artist=$i.Artist;pos=$pos;on=$on}|ConvertTo-Json -Compress}}catch{}
 $out;Start-Sleep 2}
