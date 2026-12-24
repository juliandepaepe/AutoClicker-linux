@echo off
rem Builds AutoClicker.exe on Windows 10 or 11. Nothing to install: it uses the C# compiler that comes with Windows.
setlocal
cd /d "%~dp0"
set "CSC=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" set "CSC=%WINDIR%\Microsoft.NET\Framework\v4.0.30319\csc.exe"
if not exist "%CSC%" (
  echo The C# compiler of .NET Framework 4 was not found.
  pause
  exit /b 1
)
"%CSC%" /nologo /target:winexe /platform:anycpu /optimize+ /win32icon:autoclicker.ico /out:AutoClicker.exe /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll AutoClicker.cs
if errorlevel 1 (
  echo Build failed.
  pause
  exit /b 1
)
echo Done: %CD%\AutoClicker.exe
pause
