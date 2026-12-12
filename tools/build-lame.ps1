# Builds LAME, the MP3 encoder (GNU LGPL 2.0 or later), as libmp3lame.dll from its 3.100
# release tarball, pinned by SHA-256, with Visual Studio's C compiler, and puts it in
# -Destination: beside the app, where the app loads it from (beta design §4.1). The
# Windows twin of tools/build-lame.sh; it builds what LAME's Makefile.MSVC builds for its
# DLL (the encoder and its decoder, every name include\lame.def exports), statically
# linked to the C runtime, so the DLL needs nothing beside it.
#
#   powershell -File tools\build-lame.ps1 -Destination target\debug
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'

$version = '3.100'
$sha256 = 'DDFE36CAB873794038AE2C1210557AD34857A4B6BDC515785D1DA9E175B1DA1E'
$url = "https://downloads.sourceforge.net/project/lame/lame/$version/lame-$version.tar.gz"

$work = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\lame'
New-Item -ItemType Directory -Force $work | Out-Null
$tarball = Join-Path $work "lame-$version.tar.gz"
# A release package carries the tarball beside this script, in LAME-source.
$beside = Join-Path $PSScriptRoot "lame-$version.tar.gz"
if (Test-Path $beside) {
    Copy-Item $beside $tarball
} elseif (-not (Test-Path $tarball)) {
    curl.exe -fsSL --retry 3 -o "$tarball.part" $url
    if ($LASTEXITCODE -ne 0) { throw "could not download $url" }
    Move-Item "$tarball.part" $tarball
}
if ((Get-FileHash $tarball -Algorithm SHA256).Hash -ne $sha256) {
    throw "$tarball is not LAME $version's release: its SHA-256 differs"
}

$source = Join-Path $work "lame-$version"
if (Test-Path $source) { Remove-Item -Recurse -Force $source }
tar -xzf $tarball -C $work
if ($LASTEXITCODE -ne 0) { throw "could not unpack $tarball" }
Copy-Item (Join-Path $source 'configMS.h') (Join-Path $source 'config.h')

$installer = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$studio = & $installer -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$vcvars = Join-Path $studio 'VC\Auxiliary\Build\vcvars64.bat'

# Makefile.MSVC's sources, defines and options for its DLL, on x64 (without its
# whole-program and debug-information options, which only it needs).
$sources = @(
    'bitstream', 'encoder', 'fft', 'gain_analysis', 'id3tag', 'lame', 'newmdct',
    'psymodel', 'quantize', 'quantize_pvt', 'vector\xmm_quantize_sub', 'set_get',
    'vbrquantize', 'reservoir', 'tables', 'takehiro', 'util', 'mpglib_interface',
    'VbrTag', 'presets', 'version'
) | ForEach-Object { "libmp3lame\$_.c" }
$sources += @(
    'common', 'dct64_i386', 'decode_i386', 'layer1', 'layer2', 'layer3', 'tabinit',
    'interface'
) | ForEach-Object { "mpglib\$_.c" }
$compile = 'cl /nologo /O2 /MT /w /DWin64 /DNDEBUG /DHAVE_CONFIG_H /DHAVE_MPGLIB ' +
    '/DTAKEHIRO_IEEE754_HACK /DFLOAT8=float /DREAL_IS_FLOAT=1 /I. /Iinclude /Ilibmp3lame ' +
    '/Impglib /LD /Fe:libmp3lame.dll ' + ($sources -join ' ') + ' /link /DEF:include\lame.def'
$script = Join-Path $work 'build-lame.cmd'
Set-Content $script "@call `"$vcvars`" >nul && cd /d `"$source`" && $compile"
cmd /c $script
if ($LASTEXITCODE -ne 0) { throw 'could not build libmp3lame.dll' }

New-Item -ItemType Directory -Force $Destination | Out-Null
Copy-Item (Join-Path $source 'libmp3lame.dll') (Join-Path $Destination 'libmp3lame.dll')
# The build's probe (crates/lame/probe.rs) looks again for the library once this changes.
Set-Content (Join-Path $Destination 'libmp3lame.stamp') ''
Write-Output (Join-Path $Destination 'libmp3lame.dll')
