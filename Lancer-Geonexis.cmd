@echo off
setlocal
set "GEONEXIS_APP=%~dp0releases\0.7.0\bin\geonexis-native.exe"
if not exist "%GEONEXIS_APP%" (
  echo Geonexis 0.7.0 : le fichier application est introuvable.
  pause
  exit /b 1
)
start "" "%GEONEXIS_APP%" %*
exit /b %errorlevel%
