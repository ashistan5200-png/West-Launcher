; 0.9 – 1.2 kurulumları yanında ikinci bir uygulama (west-client.exe) taşıyordu ve ana program oydu.
; Kısayolları installer.nsi yeni ana programa çevirir; burada eski dosya kapatılıp silinir.
; taskkill'e /T verilmez: güncellemede bu kurulumu eski uygulama başlatır, ağaç kapanırsa kurulum da ölür.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM west-client.exe'
  Pop $R9
  Sleep 300
  Delete "$INSTDIR\west-client.exe"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM west-client.exe'
  Pop $R9
  Delete "$INSTDIR\west-client.exe"
!macroend
