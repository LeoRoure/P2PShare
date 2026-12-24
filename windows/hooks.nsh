; Les liens p2pshare://CODE ouvrent l'application.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\p2pshare" "" "URL:P2P Share"
  WriteRegStr SHCTX "Software\Classes\p2pshare" "URL Protocol" ""
  WriteRegStr SHCTX "Software\Classes\p2pshare\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Classes\p2pshare\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegKey SHCTX "Software\Classes\p2pshare"
!macroend
