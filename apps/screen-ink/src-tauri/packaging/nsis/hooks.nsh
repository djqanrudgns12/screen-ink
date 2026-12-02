; ShookShok NSIS uninstaller hooks (Tauri 2.10.1+ template verified)
; Only deletes user app data when the user explicitly opts in during a clean uninstall
; ($DeleteAppDataCheckboxState = 1 AND $UpdateMode <> 1). Upgrades leave all settings intact.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$APPDATA\Shookshok"
    RMDir /r "$APPDATA\screen-ink"
  ${EndIf}
!macroend
