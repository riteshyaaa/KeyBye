!macro NSIS_HOOK_PREFINISHPAGE
  !define /redef MUI_FINISHPAGE_RUN_TEXT "Open KeyBye and download English if needed (35.3 MB)"
  !define /redef MUI_FINISHPAGE_RUN_FUNCTION StartKeyBye
!macroend

Function StartKeyBye
  nsis_tauri_utils::RunAsUser "$INSTDIR\keybye-desktop.exe" "--setup-english"
FunctionEnd
