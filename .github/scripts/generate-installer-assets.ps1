Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$output = Join-Path $root 'src-tauri/installer/assets'
New-Item -ItemType Directory -Force -Path $output | Out-Null

# The welcome art is stretched over the whole page by SS_REALSIZECONTROL, so the
# canvas MUST match the page aspect or the round tile turns into an ellipse.
# Measured page geometry (NSIS 3 modern UI, SimpChinese):
#   IDD_INST child rect IDC_CHILDRECT = 300 x 140 dialog units
#   SimpChinese.nlf selects SimSun 9pt (12px, half-width 6px)
#   -> 1 DLU = 1.5 px on both axes -> page is ~450 x 210 px (aspect 2.14)
# English locales use Tahoma 8pt (height unit 13/8) -> ~450 x 228 (aspect 1.98).
# The canvas below is 450 x 220 (aspect 2.05), which lands within ~5% of both.
# Rasters are emitted at 1x / 1.5x / 2x so the page always scales by at most
# ~1.25 on either axis instead of the 1.55x upscale a single 640-wide raster
# needed on a 200% monitor.

$dw = 450
$dh = 220
$tagline64 = '5a6J5YWo44CB6Ieq55Sx44CB566A5rSB55qE6IGU5py65L2T6aqM'

function Add-Glow {
  param(
    [System.Drawing.Graphics]$G,
    [int]$Cx,
    [int]$Cy,
    [int]$Rx,
    [int]$Ry,
    [System.Drawing.Color]$C,
    [int]$Steps = 40,
    [double]$Power = 2.0
  )
  for ($i = $Steps; $i -ge 1; $i--) {
    $t = $i / [double]$Steps
    $a = [int][Math]::Round($C.A * [Math]::Pow(1.0 - $t, $Power))
    if ($a -le 0) { continue }
    $w = [int][Math]::Round($Rx * 2 * $t)
    $h = [int][Math]::Round($Ry * 2 * $t)
    if ($w -le 0 -or $h -le 0) { continue }
    $brush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb($a, $C.R, $C.G, $C.B))
    $G.FillEllipse($brush, $Cx - ($w / 2), $Cy - ($h / 2), $w, $h)
    $brush.Dispose()
  }
}

function New-WelcomeArt {
  param(
    [double]$Scale,
    [string]$Path
  )

  $w = [int]($dw * $Scale)
  $h = [int]($dh * $Scale)
  $bitmap = [System.Drawing.Bitmap]::new($w, $h, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [System.Drawing.Graphics]::FromImage($bitmap)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.ScaleTransform($Scale, $Scale)

  $base = [System.Drawing.Color]::FromArgb(255, 247, 251, 255)
  $baseBrush = [System.Drawing.SolidBrush]::new($base)
  $g.FillRectangle($baseBrush, 0, 0, $dw, $dh)
  $baseBrush.Dispose()

  Add-Glow -G $g -Cx 340 -Cy 16 -Rx 150 -Ry 84 -C ([System.Drawing.Color]::FromArgb(34, 96, 205, 235)) -Steps 40 -Power 2.2
  Add-Glow -G $g -Cx 46 -Cy 205 -Rx 140 -Ry 78 -C ([System.Drawing.Color]::FromArgb(26, 150, 120, 232)) -Steps 40 -Power 2.2

  # Rounded app tile, 80 x 80 at (185, 14), centred on the 450-wide canvas.
  $tile = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $tile.AddArc(185, 14, 32, 32, 180, 90)
  $tile.AddArc(233, 14, 32, 32, 270, 90)
  $tile.AddArc(233, 62, 32, 32, 0, 90)
  $tile.AddArc(185, 62, 32, 32, 90, 90)
  $tile.CloseFigure()
  $tileBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
    [System.Drawing.Rectangle]::new(185, 14, 80, 80),
    [System.Drawing.Color]::FromArgb(255, 26, 190, 177),
    [System.Drawing.Color]::FromArgb(255, 55, 108, 235),
    [System.Drawing.Drawing2D.LinearGradientMode]::ForwardDiagonal
  )
  $g.FillPath($tileBrush, $tile)
  $tileBrush.Dispose()
  $tile.Dispose()

  # Mark: top node on two strokes landing on two lower nodes.
  $stroke = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(235, 255, 255, 255), 4.5)
  $stroke.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
  $stroke.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
  $g.DrawLine($stroke, 225, 41, 208, 71)
  $g.DrawLine($stroke, 225, 41, 243, 71)
  $stroke.Dispose()

  $node = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
  $g.FillEllipse($node, 214, 29, 23, 23)
  $g.FillEllipse($node, 198, 61, 20, 20)
  $g.FillEllipse($node, 234, 61, 20, 20)
  $node.Dispose()

  $format = [System.Drawing.StringFormat]::new()
  $format.Alignment = [System.Drawing.StringAlignment]::Center
  $format.LineAlignment = [System.Drawing.StringAlignment]::Center

  $titleBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 23, 50, 77))
  $titleFont = [System.Drawing.Font]::new('Segoe UI', 31, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
  $g.DrawString('Stellaris', $titleFont, $titleBrush, [System.Drawing.RectangleF]::new(75, 100, 300, 38), $format)
  $titleFont.Dispose()
  $titleBrush.Dispose()

  $tag = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String($tagline64))
  $tagBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 96, 117, 138))
  $tagFont = [System.Drawing.Font]::new('Microsoft YaHei UI', 15, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
  $g.DrawString($tag, $tagFont, $tagBrush, [System.Drawing.RectangleF]::new(5, 144, 440, 24), $format)
  $tagFont.Dispose()
  $tagBrush.Dispose()
  $format.Dispose()

  $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Bmp)
  $g.Dispose()
  $bitmap.Dispose()
  Write-Host ("welcome art {0}x{1} -> {2}" -f $w, $h, $Path)
}

New-WelcomeArt -Scale 1 -Path (Join-Path $output 'background.bmp')
New-WelcomeArt -Scale 1.5 -Path (Join-Path $output 'background-150.bmp')
New-WelcomeArt -Scale 2 -Path (Join-Path $output 'background-200.bmp')
