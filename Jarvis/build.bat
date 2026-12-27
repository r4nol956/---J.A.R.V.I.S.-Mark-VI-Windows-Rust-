@echo off
chcp 65001 > nul
title JARVIS RUST BUILDER
echo ========================================================
echo        JARVIS MARK-VI (RUST EDITION) СБОРКА РЕЛИЗА
echo ========================================================
echo.
set "PATH=C:\mingw64\bin;%USERPROFILE%\.cargo\bin;%PATH%"
set "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=C:\mingw64\bin\x86_64-w64-mingw32-gcc.exe"
set "CARGO_TARGET_DIR=C:\cargo_target_lld"

echo [1/3] Компиляция Rust проекта в режиме Release (LLD 23.1.1)...
cargo build --release
if errorlevel 1 (
    echo.
    echo [ОШИБКА] Сборка завершилась с ошибкой!
    pause
    exit /b 1
)

echo [2/3] Копирование JARVIS.exe в папку проекта...
taskkill /F /IM JARVIS.exe > nul 2>&1
taskkill /F /IM jarvis_rust.exe > nul 2>&1
copy /Y "C:\cargo_target_lld\release\jarvis_rust.exe" "%~dp0JARVIS.exe" > nul

echo [3/3] Копирование на Рабочий стол...
copy /Y "%~dp0JARVIS.exe" "%USERPROFILE%\Desktop\JARVIS.exe" > nul

echo.
echo ========================================================
echo  СБОРКА УСПЕШНО ЗАВЕРШЕНА!
echo  1) %~dp0JARVIS.exe
echo  2) %USERPROFILE%\Desktop\JARVIS.exe
echo ========================================================
echo.
pause
