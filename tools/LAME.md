# LAME

TinkerTone encodes MP3 files with **LAME 3.100** (<https://lame.sourceforge.io>). LAME is free software under the GNU Library General Public License, version 2 or, at your option, any later version. Its full text is in `LAME-COPYING.txt`, beside this file.

## The library

LAME is not part of the TinkerTone program. It is the separate library beside it:

- `libmp3lame.so.0` on Linux;
- `libmp3lame.0.dylib` on macOS;
- `libmp3lame.dll` on Windows.

The app loads it from its own folder when it starts, and from nowhere else. It uses any LAME from 3.99 on, and Help → About names the version it loaded. Without the library, or with one it can't use, the app works as before, except that MP3 export is listed as unavailable, with the reason.

You may put your own build of LAME in its place, changed or not, under the same name.

## Its source, as built

`LAME-source/`, beside this file, holds everything this library was built from:

- `lame-3.100.tar.gz`: LAME's own 3.100 release, as published at <https://downloads.sourceforge.net/project/lame/lame/3.100/lame-3.100.tar.gz>, SHA-256 `ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e`.
- `lame-3.100-export-list.patch`: the one change made to it, on Linux and macOS. It takes `lame_init_old` out of `include/libmp3lame.sym`, the list of names the library exports: the library doesn't define that name, and newer linkers refuse to export it. No code changes. The patch's header says the same, and when it was made.
- `build-lame.sh` and `build-lame.ps1`: the scripts that built it, with every option they used.

The library in this package was built as follows:

- **Linux** (x86-64, Ubuntu 24.04, GCC): `build-lame.sh <folder>`. It unpacks the tarball, applies the patch, and runs `./configure --enable-shared --disable-static --disable-frontend --disable-gtktest --disable-dependency-tracking` and `make`.
- **macOS** (Apple silicon, built on an Intel Mac with Xcode's Clang): the same, with `LAME_HOST=aarch64-apple-darwin` and `CC="clang -arch arm64 -mmacosx-version-min=11.0"` set, so `configure` gets `--host=aarch64-apple-darwin`.
- **Windows** (x86-64, Visual Studio): `powershell -File build-lame.ps1 -Destination <folder>`. It compiles the files LAME's `Makefile.MSVC` builds its DLL from, with that makefile's defines (`/DHAVE_CONFIG_H /DHAVE_MPGLIB /DTAKEHIRO_IEEE754_HACK /DFLOAT8=float /DREAL_IS_FLOAT=1`), `/O2 /MT`, and exports the names in `include\lame.def`. No patch is needed there.

## Rebuilding or replacing it

1. Change LAME's source if you like: unpack the tarball, make your changes, and pack it again as `lame-3.100.tar.gz` (the scripts check its SHA-256, which you then change in the script too), or build it your own way.
2. From this folder, run `LAME-source/build-lame.sh .` on Linux or macOS (it needs a C compiler and `make`), or `powershell -File LAME-source\build-lame.ps1 -Destination .` on Windows (it needs Visual Studio's C++ tools). The scripts build in `target/lame/` and put the library beside the app, in place of the old one.
3. Start the app. Help → About shows the LAME it loaded.
