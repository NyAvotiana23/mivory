; F-DIST-03 : desinstallation avec choix "Conserver mes donnees".
; L'installeur Tauri affiche une case "Supprimer les donnees de l'application", DECOCHEE par defaut :
; par defaut les donnees sont donc conservees. Tauri ne supprime que les dossiers du webview
; (%APPDATA%\com.mivory.app) ; nos donnees vivent dans %APPDATA%\mivory et %LOCALAPPDATA%\mivory,
; on les supprime ici uniquement si la case est cochee.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
    RMDir /r "$APPDATA\mivory"
    RMDir /r "$LOCALAPPDATA\mivory"
  ${EndIf}
!macroend
