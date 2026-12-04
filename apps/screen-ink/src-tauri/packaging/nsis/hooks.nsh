; ShookShok NSIS uninstaller hooks (Tauri 2.10.1+ template verified)
; Upgrades ($UpdateMode = 1) leave everything intact.
; Every other uninstall (Windows Settings, Control Panel, uninstall.exe, "uninstall first" from a newer setup):
;   - always removes regenerable data: WebView2 cache, logs, update state ($LOCALAPPDATA\${BUNDLEID})
;     and the folders left by the pre-rebrand identifier (kr.screenink.desktop)
;   - removes user data only when "Delete the application data" is checked:
;     settings ($APPDATA\Shookshok, legacy $APPDATA\screen-ink) and unfinished recordings ($TEMP\Shookshok)

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    RMDir /r "$LOCALAPPDATA\kr.screenink.desktop"
    RMDir /r "$APPDATA\kr.screenink.desktop"
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$APPDATA\Shookshok"
      RMDir /r "$APPDATA\screen-ink"
      RMDir /r "$TEMP\Shookshok"
    ${EndIf}
  ${EndIf}
!macroend
