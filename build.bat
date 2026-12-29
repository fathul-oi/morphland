@echo off
chcp 65001 >nul
title Build Morph
cd /d %~dp0

where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust belum terpasang. Mengunduh rustup...
  powershell -Command "Invoke-WebRequest https://win.rustup.rs/x86_64 -OutFile rustup-init.exe"
  rustup-init.exe -y --default-toolchain stable
  del rustup-init.exe
  set PATH=%USERPROFILE%\.cargo\bin;%PATH%
)

echo Membangun Morph (release)...
cargo build --release
if errorlevel 1 (
  echo.
  echo Build gagal. Pastikan Visual Studio Build Tools ^(workload C++^) terpasang.
  pause
  exit /b 1
)

copy /y target\release\morph.exe Morph.exe >nul
echo Selesai. Menjalankan Morph...
start "" Morph.exe
