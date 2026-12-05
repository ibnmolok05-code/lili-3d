@echo off
setlocal EnableExtensions
chcp 65001 >nul
title Lili3D - بناء التطبيق
cd /d "%~dp0"

echo ============================================
echo   Lili3D: بناء تطبيق ويندوز (Rust)
echo ============================================

rem --- 1) Rust و cargo ---
where cargo >nul 2>nul
if errorlevel 1 goto :no_cargo
for /f "delims=" %%v in ('cargo version') do echo [1/4] %%v موجود

rem --- 2) فحص الملفات ---
echo [2/4] فحص الملفات...
if not exist Cargo.toml goto :no_project

rem --- 3) بناء النسخة النهائية ---
echo [3/4] بناء Lili3D (cargo build --release)...
set "LOGFILE=%TEMP%\lili3d-build.log"
call cargo build --release -p sketcraft > "%LOGFILE%" 2>&1
set "BUILD_RC=%ERRORLEVEL%"
type "%LOGFILE%"
if "%BUILD_RC%"=="0" goto :built

rem ذاكرة غير كافية: rustc بيقع على الأجهزة الصغيرة. جرّب مرة واحدة بذاكرة أقل.
findstr /i /c:"out of memory" /c:"signal: 9" /c:"memory allocation" /c:"Killed" "%LOGFILE%" >nul
if errorlevel 1 goto :fail_build
echo.
echo [3/4] الذاكرة مش كافية، إعادة المحاولة بملف تعريف موفّر للذاكرة...
set CARGO_INCREMENTAL=0
set CARGO_PROFILE_RELEASE_DEBUG=0
call cargo build --release -p sketcraft --config profile.release.package.cadmpeg-ir.opt-level=0
if errorlevel 1 goto :fail_build
echo [3/4] تم البناء بمسار الذاكرة المنخفضة.

:built
if not exist "target\release\sketcraft.exe" goto :no_output

rem --- 4) SHA256 ---
echo [4/4] تمام. الملف: target\release\sketcraft.exe
echo.
echo SHA256:
certutil -hashfile "target\release\sketcraft.exe" SHA256 | findstr /v /i "hash certutil"
echo.
echo البرنامج مش موقّع، فويندوز SmartScreen ممكن يحذّر عند أول تشغيل.
pause
exit /b 0

:no_cargo
echo [فشل] Rust مش متسطّب. نزّله من https://rustup.rs وبعدين شغّل الملف تاني.
goto :stop
:no_project
echo [فشل] ملف Cargo.toml مش موجود. شغّل الملف من جذر مشروع Lili3D.
goto :stop
:fail_build
echo [فشل] cargo build فشل. شوف الرسالة اللي فوق.
goto :stop
:no_output
echo [فشل] البناء خلص بس الملف التنفيذي مش موجود في target\release.
goto :stop
:stop
echo.
echo البناء وقف. مفيش ملف ناقص اتسلّم.
pause
exit /b 1
