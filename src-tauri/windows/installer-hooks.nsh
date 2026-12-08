; Points d'extension de l'installateur NSIS de Tauri (`bundle > windows > nsis > installerHooks`
; dans `tauri.conf.json`).
;
; Migration « Ynov Desk » → « Ynov Desktop ». L'installateur de Tauri tire du `productName` le
; dossier d'installation, le raccourci du menu Démarrer, l'entrée « Applications installées »
; (clé Uninstall) et la valeur de démarrage automatique (clé Run). Sans ce fichier, la mise à
; jour automatique depuis 0.2.0 (installateur lancé avec `/P /UPDATE`) laisserait deux
; applications installées. Avant de copier les fichiers, NSIS_HOOK_PREINSTALL retire donc
; l'ancienne installation de l'utilisateur courant, si elle existe :
;   - ferme l'ancien exécutable s'il tourne encore (gestionnaire de redémarrage, ce chemin-là
;     seulement ; en mode interactif l'installateur demande d'abord, comme pour le nouveau) ;
;   - supprime ses deux fichiers (`ynov-desk.exe`, `uninstall.exe`) puis son dossier s'il est
;     vide, jamais rien d'autre (pas de RMDir /r) ;
;   - supprime ses raccourcis « Ynov Desk » du menu Démarrer et du Bureau s'ils visent cet
;     exécutable, en retenant lesquels existaient ;
;   - supprime ses clés de registre (`Uninstall\Ynov Desk`, `Software\Ynov Desk\Ynov Desk`) et
;     sa valeur de démarrage automatique `Run\Ynov Desk` (et `StartupApproved\Run\Ynov Desk`),
;     qui visait l'exécutable supprimé : l'application crée la sienne au premier lancement si le
;     réglage est activé (`settings::restore_autostart`).
; NSIS_HOOK_POSTINSTALL recrée ensuite sous le nouveau nom les raccourcis qui existaient (le
; modèle n'en crée aucun en mode `/UPDATE`) et fait viser le nouvel exécutable à l'épingle de la
; barre des tâches.
;
; Les données ne sont jamais touchées : l'ancien désinstalleur n'est pas lancé, et rien n'est
; supprimé dans `%APPDATA%\com.ynovdesk.app` ni `%LOCALAPPDATA%\com.ynovdesk.app` (base,
; réglages, journaux, connexion WebView2 des sites intégrés), ni dans le Gestionnaire
; d'identification Windows (service `com.ynovdesk.app`), ni dans `Documents\Ynov Desk`. Ils sont
; rangés sous l'identifiant, qui ne change pas. Voir aussi docs/RELEASING.md.
;
; Ce fichier est inclus en tête de `installer.nsi`, avant les `!define` du modèle : il ne déclare
; que des constantes, des variables et des macros, développées là où le modèle les insère
; (section Install), quand PRODUCTNAME, MAINBINARYNAME, $PassiveMode, $NoShortcutMode et les
; macros CheckIfAppIsRunning, IsShortcutTarget, SetShortcutTarget et SetLnkAppUserModelId
; existent.

; Ancien `productName` et ancien `publisher`. Redéfinissables avant l'inclusion de ce fichier
; pour tester la migration sur une installation factice, sans toucher à une vraie installation
; « Ynov Desk ».
!define /ifndef YD_LEGACY_NAME "Ynov Desk"
!define /ifndef YD_LEGACY_PUBLISHER "Ynov Desk"

!define YD_LEGACY_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${YD_LEGACY_NAME}"
!define YD_LEGACY_MANUKEY "Software\${YD_LEGACY_PUBLISHER}"
!define YD_LEGACY_MANUPRODUCTKEY "${YD_LEGACY_MANUKEY}\${YD_LEGACY_NAME}"
!define YD_RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define YD_STARTUPAPPROVEDKEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
!define YD_TASKBARPIN "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\${YD_LEGACY_NAME}.lnk"

; Dossier de l'ancienne installation, vide s'il n'y en a pas
Var YdLegacyDir
; Chemin complet de son exécutable
Var YdLegacyExe
; 1 quand son raccourci du menu Démarrer, du Bureau, ou son épingle de la barre des tâches existait
Var YdLegacyStartMenu
Var YdLegacyDesktop
Var YdLegacyPinned

!macro NSIS_HOOK_PREINSTALL
  StrCpy $YdLegacyDir ""
  StrCpy $YdLegacyStartMenu 0
  StrCpy $YdLegacyDesktop 0
  StrCpy $YdLegacyPinned 0

  !if "${PRODUCTNAME}" != "${YD_LEGACY_NAME}"
    ; L'installation de 0.2.0 est toujours par utilisateur (`installMode: currentUser`)
    ReadRegStr $0 HKCU "${YD_LEGACY_UNINSTKEY}" "UninstallString"
    ${If} $0 != ""
      DetailPrint "Remplacement de ${YD_LEGACY_NAME} par ${PRODUCTNAME}"

      ; Dossier d'installation : écrit sans guillemets dans la clé du fabricant,
      ; entre guillemets dans InstallLocation
      ReadRegStr $YdLegacyDir HKCU "${YD_LEGACY_MANUPRODUCTKEY}" ""
      ${If} $YdLegacyDir == ""
        ReadRegStr $YdLegacyDir HKCU "${YD_LEGACY_UNINSTKEY}" "InstallLocation"
        StrCpy $0 $YdLegacyDir 1
        StrCpy $1 $YdLegacyDir "" -1
        ${If} $0 == "$\""
        ${AndIf} $1 == "$\""
          StrCpy $YdLegacyDir $YdLegacyDir -1 1
        ${EndIf}
      ${EndIf}

      ${If} $YdLegacyDir != ""
        ReadRegStr $YdLegacyExe HKCU "${YD_LEGACY_UNINSTKEY}" "MainBinaryName"
        ${If} $YdLegacyExe == ""
          StrCpy $YdLegacyExe "${MAINBINARYNAME}.exe"
        ${EndIf}
        StrCpy $YdLegacyExe "$YdLegacyDir\$YdLegacyExe"

        ; La mise à jour automatique ferme l'ancienne application avant de lancer l'installateur ;
        ; une installation lancée à la main la trouve peut-être ouverte. Même contrôle que pour le
        ; nouvel exécutable : fermée sans question en mode passif ou silencieux, après accord en
        ; mode interactif (Annuler arrête l'installation avant toute suppression).
        !insertmacro CheckIfAppIsRunning "$YdLegacyExe" "${YD_LEGACY_NAME}"

        ; Raccourcis qui visent l'ancien exécutable
        !insertmacro IsShortcutTarget "$SMPROGRAMS\${YD_LEGACY_NAME}.lnk" "$YdLegacyExe"
        Pop $0
        ${If} $0 = 1
          StrCpy $YdLegacyStartMenu 1
          Delete "$SMPROGRAMS\${YD_LEGACY_NAME}.lnk"
        ${EndIf}
        !insertmacro IsShortcutTarget "$DESKTOP\${YD_LEGACY_NAME}.lnk" "$YdLegacyExe"
        Pop $0
        ${If} $0 = 1
          StrCpy $YdLegacyDesktop 1
          Delete "$DESKTOP\${YD_LEGACY_NAME}.lnk"
        ${EndIf}
        ; L'épingle est gardée (Windows ne laisse pas un programme épingler) et visera le
        ; nouvel exécutable une fois copié
        !insertmacro IsShortcutTarget "${YD_TASKBARPIN}" "$YdLegacyExe"
        Pop $0
        ${If} $0 = 1
          StrCpy $YdLegacyPinned 1
        ${EndIf}

        ; Les fichiers de l'ancienne installation, et rien d'autre : pas de RMDir /r. Un fichier
        ; encore verrouillé est supprimé au prochain redémarrage, le dossier aussi s'il est vide.
        ; Si l'ancien dossier est le nouveau (choisi à la page Dossier ou avec `/D=`), le modèle
        ; remplace ces deux fichiers : une suppression différée effacerait le nouvel exécutable.
        ${If} $YdLegacyDir != $INSTDIR
          Delete /REBOOTOK "$YdLegacyExe"
          Delete /REBOOTOK "$YdLegacyDir\uninstall.exe"
          RMDir /REBOOTOK "$YdLegacyDir"
        ${EndIf}
      ${EndIf}

      DeleteRegKey HKCU "${YD_LEGACY_UNINSTKEY}"
      DeleteRegKey HKCU "${YD_LEGACY_MANUPRODUCTKEY}"
      DeleteRegKey /ifempty HKCU "${YD_LEGACY_MANUKEY}"
      DeleteRegValue HKCU "${YD_RUNKEY}" "${YD_LEGACY_NAME}"
      DeleteRegValue HKCU "${YD_STARTUPAPPROVEDKEY}" "${YD_LEGACY_NAME}"
    ${EndIf}
  !endif
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $YdLegacyDir != ""
    ; Le modèle ne crée aucun raccourci en mode `/UPDATE` (mise à jour automatique) :
    ; on recrée sous le nouveau nom ceux de l'ancienne installation, avec l'AppUserModelID
    ; (l'identifiant) qui donne leur nom et leur icône aux notifications. Sans
    ; `startMenuFolder`, le modèle les range aussi à la racine du menu Démarrer.
    ${If} $NoShortcutMode <> 1
      ${If} $YdLegacyStartMenu = 1
        CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
        !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      ${EndIf}
      ${If} $YdLegacyDesktop = 1
        CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
        !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
      ${EndIf}
    ${EndIf}
    ${If} $YdLegacyPinned = 1
      !insertmacro SetShortcutTarget "${YD_TASKBARPIN}" "$INSTDIR\${MAINBINARYNAME}.exe"
    ${EndIf}
  ${EndIf}
!macroend
