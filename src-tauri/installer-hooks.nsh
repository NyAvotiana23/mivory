; F-DIST-03 : desinstallation avec choix "Conserver mes donnees".
; L'installeur Tauri affiche une case "Supprimer les donnees de l'application", DECOCHEE par defaut :
; par defaut les donnees sont donc conservees. Tauri ne supprime que les dossiers du webview
; (%APPDATA%\com.ainote.app) ; nos donnees vivent dans %APPDATA%\ai-note et %LOCALAPPDATA%\ai-note,
; on les supprime ici uniquement si la case est cochee.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
    RMDir /r "$APPDATA\ai-note"
    RMDir /r "$LOCALAPPDATA\ai-note"
  ${EndIf}
!macroend
