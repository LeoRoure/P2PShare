# Regenere icon.ico et icon.png.
Add-Type -AssemblyName System.Drawing
function New-Png([int]$s) {
  $bmp = New-Object System.Drawing.Bitmap($s, $s)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'
  $r = $s * 0.22
  $path = New-Object System.Drawing.Drawing2D.GraphicsPath
  $path.AddArc(0, 0, 2*$r, 2*$r, 180, 90)
  $path.AddArc($s-2*$r, 0, 2*$r, 2*$r, 270, 90)
  $path.AddArc($s-2*$r, $s-2*$r, 2*$r, 2*$r, 0, 90)
  $path.AddArc(0, $s-2*$r, 2*$r, 2*$r, 90, 90)
  $path.CloseFigure()
  $g.FillPath((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(47, 79, 216))), $path)
  $white = [System.Drawing.Brushes]::White
  $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::White, [single]($s * 0.09))
  $g.DrawLine($pen, [single]($s*0.26), [single]($s*0.5), [single]($s*0.74), [single]($s*0.5))
  $d = $s * 0.26
  $g.FillEllipse($white, [single]($s*0.13), [single](($s-$d)/2), [single]$d, [single]$d)
  $g.FillEllipse($white, [single]($s*0.61), [single](($s-$d)/2), [single]$d, [single]$d)
  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  ,$ms.ToArray()
}
$sizes = 16, 24, 32, 48, 64, 256
$pngs = @(); foreach ($s in $sizes) { $pngs += ,(New-Png $s) }
$out = New-Object System.IO.MemoryStream
$w = New-Object System.IO.BinaryWriter($out)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $b = [byte]($sizes[$i] % 256)
  $w.Write($b); $w.Write($b); $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([uint16]1); $w.Write([uint16]32)
  $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$offset)
  $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write([byte[]]$p) }
$w.Flush()
[System.IO.File]::WriteAllBytes("$PSScriptRoot\icon.ico", $out.ToArray())
[System.IO.File]::WriteAllBytes("$PSScriptRoot\icon.png", (New-Png 256))
