!macro NSIS_HOOK_PREINSTALL
  ; Stop any running legacy AI Usage Popup instance (installed or portable) before installing
  nsExec::Exec 'taskkill /F /IM "ai-usage-popup.exe"'
  nsExec::Exec 'taskkill /F /IM "ai-usage-popup-portable.exe"'
  Sleep 400

  ; Silently uninstall legacy "AI Usage Popup" (v0.1.x) if installed via NSIS
  IfFileExists "$LOCALAPPDATA\AI Usage Popup\uninstall.exe" 0 +2
    nsExec::Exec '"$LOCALAPPDATA\AI Usage Popup\uninstall.exe" /S _?=$LOCALAPPDATA\AI Usage Popup'

  ; Remove leftover legacy install directory, shortcuts, uninstall entry, and autostart entry
  RMDir /r "$LOCALAPPDATA\AI Usage Popup"
  Delete "$DESKTOP\AI Usage Popup.lnk"
  Delete "$SMPROGRAMS\AI Usage Popup.lnk"
  RMDir /r "$SMPROGRAMS\AI Usage Popup"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AI Usage Popup"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AI Usage Popup"
!macroend
