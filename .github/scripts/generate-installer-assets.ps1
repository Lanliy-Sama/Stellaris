Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$output = Join-Path $root 'src-tauri/installer/assets'
New-Item -ItemType Directory -Force -Path $output | Out-Null

# Design canvas. installer.nsi fits this to the page with ONE factor for both
# axes (see GetClientRect there), so the artwork is never squashed even if the
# window is dragged to an odd shape. That single factor is the fix for the
# "stretched installer looks ugly" bug: SS_REALSIZECONTROL used to scale X and Y
# independently, turning the round tile into an ellipse and widening the type.
$dw = 640
$dh = 460

# Base colour is ALSO the page background colour in installer.nsi. Every pixel
# at the canvas border must be exactly this value, then the letterbox margin the
# page leaves around the art is invisible instead of a hard seam.
$br = 247
$bg = 251
$bb = 255

$tagline64 = '5a6J5YWo44CB6Ieq55Sx44CB566A5rSB55qE6IGU5py65L2T6aqM'

# Draws concentric ellipses from the rim inward; the largest is fully
# transparent so it can never touch the border, and alpha rises toward the centre.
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

  # Fill with the exact page colour, then only soft glows that stop well before
  # the border. No diagonal wash: a wash would make the border colour vary and
  # the letterbox margin could not be matched by a single page colour.
  $base = [System.Drawing.Color]::FromArgb(255, $br, $bg, $bb)
  $baseBrush = [System.Drawing.SolidBrush]::new($base)
  $g.FillRectangle($baseBrush, 0, 0, $dw, $dh)
  $baseBrush.Dispose()

  Add-Glow -G $g -Cx 508 -Cy 86 -Rx 104 -Ry 74 -C ([System.Drawing.Color]::FromArgb(30, 96, 205, 235)) -Steps 40 -Power 2.2
  Add-Glow -G $g -Cx 132 -Cy 374 -Rx 96 -Ry 68 -C ([System.Drawing.Color]::FromArgb(22, 150, 120, 232)) -Steps 40 -Power 2.2

  # Rounded app tile at (280,44) size 80: teal to indigo.
  $tile = [System.Drawing.Drawing2D.GraphicsPath]::new()
  $tile.AddArc(280, 44, 32, 32, 180, 90)
  $tile.AddArc(328, 44, 32, 32, 270, 90)
  $tile.AddArc(328, 92, 32, 32, 0, 90)
  $tile.AddArc(280, 92, 32, 32, 90, 90)
  $tile.CloseFigure()
  $tileBrush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
    [System.Drawing.Rectangle]::new(280, 44, 80, 80),
    [System.Drawing.Color]::FromArgb(255, 26, 190, 177),
    [System.Drawing.Color]::FromArgb(255, 55, 108, 235),
    [System.Drawing.Drawing2D.LinearGradientMode]::ForwardDiagonal
  )
  $g.FillPath($tileBrush, $tile)
  $tileBrush.Dispose()
  $tile.Dispose()

  $stroke = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(235, 255, 255, 255), 4.5)
  $stroke.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
  $stroke.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
  $g.DrawLine($stroke, 320, 71, 303, 101)
  $g.DrawLine($stroke, 320, 71, 338, 101)
  $stroke.Dispose()

  $node = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
  $g.FillEllipse($node, 309, 59, 23, 23)
  $g.FillEllipse($node, 293, 91, 20, 20)
  $g.FillEllipse($node, 329, 91, 20, 20)
  $node.Dispose()

  $format = [System.Drawing.StringFormat]::new()
  $format.Alignment = [System.Drawing.StringAlignment]::Center
  $format.LineAlignment = [System.Drawing.StringAlignment]::Center

  $titleBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 23, 50, 77))
  $titleFont = [System.Drawing.Font]::new('Segoe UI', 31, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
  $g.DrawString('Stellaris', $titleFont, $titleBrush, [System.Drawing.RectangleF]::new(170, 146, 300, 44), $format)
  $titleFont.Dispose()
  $titleBrush.Dispose()

  $tag = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String($tagline64))
  $tagBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 96, 117, 138))
  $tagFont = [System.Drawing.Font]::new('Microsoft YaHei UI', 15, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
  $g.DrawString($tag, $tagFont, $tagBrush, [System.Drawing.RectangleF]::new(100, 200, 440, 32), $format)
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
