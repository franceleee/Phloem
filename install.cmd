@echo off
rem Double-click to install or update Phloem. It asks only for the install folder.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
if errorlevel 1 (echo. & echo Install did not finish. See the message above.)
pause
