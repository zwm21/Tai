; The window of the setup and the uninstaller, and the steps around replacing the program. Included by installer.nsi in
; place of the stock page declarations; every text is in text.nsh. UTF-8 without a byte order mark.
;
; One flat window drawn with nsDialogs and GDI+. The buttons are real buttons drawn through NM_CUSTOMDRAW, so Tab,
; Space and screen readers work. The controls of the classic wizard stay alive but hidden, because NSIS talks to them.
; All sizes are pixels at 96 DPI.

!if ${NSIS_PTR_SIZE} <> 4
  !error "GDI+ takes floats, which are passed as 32-bit integers here: this works in an x86 setup only"
!endif
!if "${INSTALLMODE}" != "currentUser"
  !error "there is no page to choose the install mode"
!endif
!if "${ALLOWDOWNGRADES}" != "true"
  !error "the page for a newer installed version always offers to go on"
!endif

!define EXE "${MAINBINARYNAME}.exe"
!define NEW_EXE "${MAINBINARYNAME}.new.exe"
!define NEW_UNINSTALLER "uninstall.new.exe"

!define WIN_W 460
!define WIN_H 420
!define WM_OUTER_NEXT 0x408
!define /ifndef STM_SETIMAGE 0x0172
!define /ifndef DM_SETDEFID 0x0401
!define NM_CUSTOMDRAW -12
!define CDRF_SKIPDEFAULT 4
!define CDIS_FOCUS 0x10
!define CDIS_HOT 0x40
!define CDIS_SHOWKEYBOARDCUES 0x200
; floats as bit patterns
!define F0 0
!define F1 0x3F800000
!define F2 0x40000000
!define F3 0x40400000
!define F90 0x42B40000
!define F180 0x43340000
!define F270 0x43870000

; Read by the stock template
Var ExistingVersionKind
Var DeleteAppDataCheckboxState

Var Mode        ; what the folder holds: "install" nothing, "update" an older, "same", "newer"
Var HadExe      ; 1 = there was a program in the folder before
Var HadRemover  ; 1 = there was an uninstaller in the folder before
Var WantDesktop ; 1 = create the desktop shortcut (window only, /S and /P follow the template)
Var FromTai     ; 1 = started by Tai, which ends now
Var WasRunning  ; 1 = Tai ran and this setup closed it
Var TaiRuns     ; processes of Tai that run from the folder, -1 = not known
Var TaiList     ; and which: RM_UNIQUE_PROCESS (process id, start time) of 12 bytes each, 0 = no memory yet
Var OtherName   ; another program that has the exe open
Var NewExe      ; open handle of the new exe until it is put in place
Var NeedMb
Var Reason      ; why it failed, empty = the text of the progress page
Var Windowed    ; 1 = there is a progress page
Var Finished    ; 1 = the last page: closing the window is no cancelling
Var Left        ; 1 = the uninstaller left records behind
Var Unlinked    ; 1 = it removed a link to a folder, whose files stay

Var Plain       ; 1 = high contrast: native controls, no own colours
Var Dark
Var Dpi
Var Face
Var FontTitle
Var FontBody
Var FontSmall
Var FontButton
Var GdiToken
Var Dialog
Var Ctl
Var BtnMain
Var BtnSecond
Var RowFolder
Var Check
Var Hint
Var Danger      ; 1 = the main button is red
Var X
Var Y
Var CX
Var CY
; GDI 0xBBGGRR, GDI+ 0xAARRGGBB
Var PageBgr
Var TextBgr
Var MutedBgr
Var BorderArgb
Var BoxArgb     ; the empty tick box
Var HoverArgb
Var MainArgb
Var MainHoverArgb
Var MainTextBgr
Var DangerArgb
Var DangerHoverArgb
Var DangerTextBgr
Var EvHwnd
Var EvCode
Var EvPtr

AllowSkipFiles off ; a file that cannot be written stops the setup, also with /S
ShowInstDetails nevershow
ShowUninstDetails nevershow

!define MUI_CUSTOMFUNCTION_GUIINIT FlatInit
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.FlatInit
!define MUI_CUSTOMFUNCTION_ABORT OnCloseWindow
!define MUI_CUSTOMFUNCTION_UNABORT un.OnCloseWindow

Page custom PageStart "" " "
; Never shown, the template's shortcut macros need it
!define MUI_PAGE_CUSTOMFUNCTION_PRE Skip
!insertmacro MUI_PAGE_STARTMENU Application $AppStartMenuFolder
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ShowProgress
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE LeaveProgress
!insertmacro MUI_PAGE_INSTFILES
; Without /ENABLECANCEL the X and Esc do nothing on the last page
Page custom PageDone "" " " /ENABLECANCEL

UninstPage custom un.PageStart "" " "
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.ShowProgress
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.LeaveProgress
!insertmacro MUI_UNPAGE_INSTFILES
UninstPage custom un.PageDone "" " " /ENABLECANCEL

; ---- drawing helpers --------------------------------------------------------------------------------------------

!macro Px out value
  IntOp ${out} ${value} * $Dpi
  IntOp ${out} ${out} / 96
!macroend
!define Px "!insertmacro Px"

!macro Place l t w h
  ${Px} $X ${l}
  ${Px} $Y ${t}
  ${Px} $CX ${w}
  ${Px} $CY ${h}
!macroend
!define Place "!insertmacro Place"

; Text colour on the colour of the page. SetCtlColors takes constants only.
!macro Ink hwnd light dark
  ${If} $Plain = 0
    ${If} $Dark = 1
      SetCtlColors ${hwnd} ${dark} 0x09090B
    ${Else}
      SetCtlColors ${hwnd} ${light} 0xFFFFFF
    ${EndIf}
  ${EndIf}
!macroend
!define InkText "!insertmacro Ink $Ctl 0x09090B 0xFAFAFA"
!define InkMuted "!insertmacro Ink $Ctl 0x71717A 0xA1A1AA"

!macro Font out size weight
  ${Px} $0 ${size}
  IntOp $0 0 - $0
  System::Call 'gdi32::CreateFontW(i r0, i 0, i 0, i 0, i ${weight}, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "$Face") p .s'
  Pop ${out}
!macroend

!macro Dwm attribute value
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i ${attribute}, *i ${value}, i 4) i .r0'
!macroend

; Rounded rectangle on the graphics $R1; an empty fill draws the line only
!macro Round x y w h r fill line
  System::Call 'gdiplus::GdipCreatePath(i 0, *p .R2)'
  ${Px} $R9 ${r}
  IntOp $R9 $R9 * 2
  IntOp $R7 ${x} + ${w}
  IntOp $R7 $R7 - $R9
  IntOp $R8 ${y} + ${h}
  IntOp $R8 $R8 - $R9
  System::Call 'gdiplus::GdipAddPathArcI(p R2, i ${x}, i ${y}, i R9, i R9, i ${F180}, i ${F90})'
  System::Call 'gdiplus::GdipAddPathArcI(p R2, i R7, i ${y}, i R9, i R9, i ${F270}, i ${F90})'
  System::Call 'gdiplus::GdipAddPathArcI(p R2, i R7, i R8, i R9, i R9, i ${F0}, i ${F90})'
  System::Call 'gdiplus::GdipAddPathArcI(p R2, i ${x}, i R8, i R9, i R9, i ${F90}, i ${F90})'
  System::Call 'gdiplus::GdipClosePathFigure(p R2)'
  ${If} "${fill}" != ""
    System::Call 'gdiplus::GdipCreateSolidFill(i ${fill}, *p .R3)'
    System::Call 'gdiplus::GdipFillPath(p R1, p R3, p R2)'
    System::Call 'gdiplus::GdipDeleteBrush(p R3)'
  ${EndIf}
  System::Call 'gdiplus::GdipCreatePen1(i ${line}, i ${F1}, i 2, *p .R4)'
  System::Call 'gdiplus::GdipDrawPath(p R1, p R4, p R2)'
  System::Call 'gdiplus::GdipDeletePen(p R4)'
  System::Call 'gdiplus::GdipDeletePath(p R2)'
!macroend

; The text $R5 on the device context $5
!macro DrawIn l t r b colour flags
  System::Call '*(i ${l}, i ${t}, i ${r}, i ${b}) p .R8'
  System::Call 'gdi32::SetTextColor(p r5, i ${colour})'
  System::Call 'user32::DrawTextW(p r5, w R5, i -1, p R8, i ${flags})'
  System::Free $R8
!macroend

!macro Label l t w h font text style
  ${Place} ${l} ${t} ${w} ${h}
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_NOPREFIX}|${style} 0 $X $Y $CX $CY "${text}"
  Pop $Ctl
  SendMessage $Ctl ${WM_SETFONT} ${font} 0
!macroend

!macro Control out style l t w h font text
  ${Place} ${l} ${t} ${w} ${h}
  nsDialogs::CreateControl BUTTON ${DEFAULT_STYLES}|${WS_TABSTOP}|${style} 0 $X $Y $CX $CY "${text}"
  Pop ${out}
  SendMessage ${out} ${WM_SETFONT} ${font} 0
  !insertmacro Ink ${out} 0x09090B 0xFAFAFA
  ${If} $Plain = 0
    ${NSD_OnNotify} ${out} ${un}OnDraw
  ${EndIf}
!macroend

!macro Button out l t w text click
  !insertmacro Control ${out} 0 ${l} ${t} ${w} 44 $FontButton "${text}"
  ${NSD_OnClick} ${out} ${un}${click}
!macroend

; The button that has the focus, and that Enter presses also from the tick box
!macro FocusOn button
  ${NSD_SetFocus} ${button}
  System::Call 'user32::GetDlgCtrlID(p ${button}) i .r0'
  SendMessage $Dialog ${DM_SETDEFID} $0 0
!macroend

; The icon of this exe in the size of the monitor
!macro Logo
  System::Call 'kernel32::GetModuleHandleW(p 0) p .r1'
  ${Px} $2 72
  System::Call 'comctl32::LoadIconWithScaleDown(p r1, p 103, i r2, i r2, *p .r3) i .r0'
  SendMessage $Ctl ${STM_SETIMAGE} 1 $3
!macroend

!macro OpenPage
  nsDialogs::Create 1018
  Pop $Dialog
  ${IfThen} $Dialog == error ${|} Abort ${|}
  StrCpy $BtnMain 0
  StrCpy $BtnSecond 0
  StrCpy $RowFolder 0
  StrCpy $Check 0
  StrCpy $Danger 0
  !insertmacro Ink $Dialog 0x09090B 0xFAFAFA
  !insertmacro Label 194 36 72 72 0 "" ${SS_ICON}
  ${InkText}
  !insertmacro Logo
!macroend

; The text has two lines at most
!macro Heading title text
  !insertmacro Label 20 122 420 34 $FontTitle "${title}" ${SS_CENTER}
  ${InkText}
  !insertmacro Label 20 160 420 44 $FontBody "${text}" ${SS_CENTER}
  ${InkMuted}
!macroend

; ---- in the setup and in the uninstaller ------------------------------------------------------------------------

!macro Both un

Function ${un}FlatInit
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
  ${IfThen} $0 < 96 ${|} StrCpy $0 96 ${|}
  StrCpy $Dpi $0
  ; The window keeps its size on a monitor with another scaling; the dialog manager would move the controls but not
  ; what is drawn here. DDC_DISABLE_ALL
  System::Call 'user32::SetDialogDpiChangeBehavior(p $HWNDPARENT, i 1, i 1)'

  ; HIGHCONTRASTW, HCF_HIGHCONTRASTON
  System::Call '*(i 12, i 0, p 0) p .r1'
  System::Call 'user32::SystemParametersInfoW(i 0x42, i 12, p r1, i 0)'
  System::Call '*$1(i, i .r0)'
  System::Free $1
  IntOp $Plain $0 & 1

  StrCpy $Dark 0
  ClearErrors
  ReadRegDWORD $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "AppsUseLightTheme"
  ${IfNot} ${Errors}
  ${AndIf} $0 = 0
    StrCpy $Dark 1
  ${EndIf}
  ${If} $Dark = 1
    StrCpy $PageBgr 0x0B0909
    StrCpy $TextBgr 0xFAFAFA
    StrCpy $MutedBgr 0xAAA1A1
    StrCpy $BorderArgb 0xFF27272A
    StrCpy $BoxArgb 0xFF71717A
    StrCpy $HoverArgb 0xFF18181B
    StrCpy $MainArgb 0xFFFAFAFA
    StrCpy $MainHoverArgb 0xFFE4E4E7
    StrCpy $MainTextBgr 0x1B1818
    StrCpy $DangerArgb 0xFFF87171
    StrCpy $DangerHoverArgb 0xFFFCA5A5
    StrCpy $DangerTextBgr 0x0B0909
  ${Else}
    StrCpy $PageBgr 0xFFFFFF
    StrCpy $TextBgr 0x0B0909
    StrCpy $MutedBgr 0x7A7171
    StrCpy $BorderArgb 0xFFE4E4E7
    StrCpy $BoxArgb 0xFFA1A1AA
    StrCpy $HoverArgb 0xFFF4F4F5
    StrCpy $MainArgb 0xFF18181B
    StrCpy $MainHoverArgb 0xFF27272A
    StrCpy $MainTextBgr 0xFAFAFA
    StrCpy $DangerArgb 0xFFDC2626
    StrCpy $DangerHoverArgb 0xFFB91C1C
    StrCpy $DangerTextBgr 0xFFFFFF
  ${EndIf}

  System::Call '*(i 1, p 0, i 0, i 0) p .r1'
  System::Call 'gdiplus::GdiplusStartup(*p .r0, p r1, p 0) i .r2'
  StrCpy $GdiToken $0
  System::Free $1

  StrCpy $Face "Segoe UI"
  ${If} $LANGUAGE = 2052
    StrCpy $Face "Microsoft YaHei UI"
  ${EndIf}
  !insertmacro Font $FontTitle 24 600
  !insertmacro Font $FontBody 14 400
  !insertmacro Font $FontSmall 13 400
  !insertmacro Font $FontButton 14 600
  !insertmacro Ink $HWNDPARENT 0x09090B 0xFAFAFA

  ; Hide the controls of the wizard, out of reach of Tab
  StrCpy $1 0
  ${Do}
    FindWindow $1 "" "" $HWNDPARENT $1
    ${IfThen} $1 = 0 ${|} ${ExitDo} ${|}
    System::Call 'user32::SetWindowPos(p r1, p 0, i -4000, i -4000, i 0, i 0, i 0x95)'
  ${Loop}

  ; The wanted client area and the frame of the window, in the middle of its monitor
  System::Call '*(i, i, i, i) p .r9'
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r9)'
  System::Call '*$9(i .r1, i .r2, i .r3, i .r4)'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r9)'
  System::Call '*$9(i, i, i .r5, i .r6)'
  System::Free $9
  ${Px} $7 ${WIN_W}
  ${Px} $8 ${WIN_H}
  ; nsDialogs puts its pages on this control
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i r7, i r8, i 0x14)'
  IntOp $7 $7 + $3
  IntOp $7 $7 - $1
  IntOp $7 $7 - $5
  IntOp $8 $8 + $4
  IntOp $8 $8 - $2
  IntOp $8 $8 - $6
  System::Call 'user32::MonitorFromWindow(p $HWNDPARENT, i 2) p .r0'
  System::Call '*(i 40, i, i, i, i, i, i, i, i, i) p .r9'
  System::Call 'user32::GetMonitorInfoW(p r0, p r9)'
  System::Call '*$9(i, i, i, i, i, i .r1, i .r2, i .r3, i .r4, i)'
  System::Free $9
  IntOp $5 $1 + $3
  IntOp $5 $5 - $7
  IntOp $5 $5 / 2
  IntOp $6 $2 + $4
  IntOp $6 $6 - $8
  IntOp $6 $6 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r5, i r6, i r7, i r8, i 0x14)'

  ; Caption in the colours of the page, round corners. Windows 10 knows the first one only and ignores the others.
  ${If} $Plain = 0
    !insertmacro Dwm 20 $Dark
    !insertmacro Dwm 33 2
    !insertmacro Dwm 35 $PageBgr
    !insertmacro Dwm 36 $MutedBgr
  ${EndIf}
FunctionEnd

Function ${un}OnDraw
  Pop $EvHwnd
  Pop $EvCode
  Pop $EvPtr
  ${IfThen} $EvCode <> ${NM_CUSTOMDRAW} ${|} Return ${|}
  System::Store S
  ; NMCUSTOMDRAW: hwnd, id, code, stage, dc, rectangle, item, state
  System::Call '*$EvPtr(p, p, i, i .r4, p .r5, i .r6, i .r7, i .r8, i .r9, p, i .R0)'
  ${If} $4 <> 1 ; CDDS_PREPAINT
    System::Store L
    Return
  ${EndIf}

  IntOp $0 $EvPtr + 20
  System::Call 'gdi32::CreateSolidBrush(i $PageBgr) p .r1'
  System::Call 'user32::FillRect(p r5, p r0, p r1)'
  System::Call 'gdi32::DeleteObject(p r1)'
  System::Call 'gdiplus::GdipCreateFromHDC(p r5, *p .R1)'
  System::Call 'gdiplus::GdipSetSmoothingMode(p R1, i 4)'
  SendMessage $EvHwnd ${WM_GETFONT} 0 0 $R6
  System::Call 'gdi32::SelectObject(p r5, p R6) p .s'
  System::Call 'gdi32::SetBkMode(p r5, i 1)'
  System::Call 'user32::GetWindowTextW(p $EvHwnd, w .R5, i ${NSIS_MAX_STRLEN})'
  IntOp $8 $8 - 1 ; a line of 1 px inside
  IntOp $9 $9 - 1
  IntOp $1 $R0 & ${CDIS_HOT}

  ${If} $EvHwnd = $Check
    ${Px} $2 18
    IntOp $3 $9 - $2
    IntOp $3 $3 / 2
    SendMessage $EvHwnd ${BM_GETCHECK} 0 0 $4
    ${If} $4 = 1
      !insertmacro Round 0 $3 $2 $2 4 $MainArgb $MainArgb
      StrCpy $R4 ${F2}
      ${IfThen} $Dpi >= 144 ${|} StrCpy $R4 ${F3} ${|}
      StrCpy $R9 0xFFFAFAFA
      ${IfThen} $Dark = 1 ${|} StrCpy $R9 0xFF18181B ${|}
      System::Call 'gdiplus::GdipCreatePen1(i R9, i R4, i 2, *p .R3)'
      ; the tick: (4,9) (8,13) (14,5) in a box of 18 px
      ${Px} $R7 4
      ${Px} $R8 9
      IntOp $R8 $R8 + $3
      ${Px} $6 8
      ${Px} $7 13
      IntOp $7 $7 + $3
      System::Call 'gdiplus::GdipDrawLineI(p R1, p R3, i R7, i R8, i r6, i r7)'
      ${Px} $R7 14
      ${Px} $R8 5
      IntOp $R8 $R8 + $3
      System::Call 'gdiplus::GdipDrawLineI(p R1, p R3, i r6, i r7, i R7, i R8)'
      System::Call 'gdiplus::GdipDeletePen(p R3)'
    ${Else}
      StrCpy $4 ""
      ${IfThen} $1 <> 0 ${|} StrCpy $4 $HoverArgb ${|}
      !insertmacro Round 0 $3 $2 $2 4 $4 $BoxArgb
    ${EndIf}
    ${Px} $2 28
    !insertmacro DrawIn $2 0 $8 $9 $TextBgr 0x824 ; left, middle, one line, no prefix
  ${ElseIf} $EvHwnd = $RowFolder
    StrCpy $4 ""
    ${IfThen} $1 <> 0 ${|} StrCpy $4 $HoverArgb ${|}
    !insertmacro Round 0 0 $8 $9 8 $4 $BorderArgb
    ${Px} $2 14
    ${Px} $3 84
    StrCpy $R5 "$(ui_folder)"
    !insertmacro DrawIn $2 0 $3 $9 $MutedBgr 0x824
    IntOp $4 $8 - $2
    StrCpy $R5 "$(ui_change)"
    !insertmacro DrawIn $2 0 $4 $9 $TextBgr 0x826 ; right
    ${Px} $4 70
    IntOp $4 $8 - $4
    StrCpy $R5 $INSTDIR
    !insertmacro DrawIn $3 0 $4 $9 $TextBgr 0x4824 ; dots in the middle of a long path
  ${Else}
    ${If} $EvHwnd = $BtnSecond
      StrCpy $2 ""
      ${IfThen} $1 <> 0 ${|} StrCpy $2 $HoverArgb ${|}
      StrCpy $3 $TextBgr
      StrCpy $4 $BorderArgb
    ${ElseIf} $Danger = 1
      StrCpy $2 $DangerArgb
      ${IfThen} $1 <> 0 ${|} StrCpy $2 $DangerHoverArgb ${|}
      StrCpy $3 $DangerTextBgr
      StrCpy $4 $2
    ${Else}
      StrCpy $2 $MainArgb
      ${IfThen} $1 <> 0 ${|} StrCpy $2 $MainHoverArgb ${|}
      StrCpy $3 $MainTextBgr
      StrCpy $4 $2
    ${EndIf}
    !insertmacro Round 0 0 $8 $9 8 $2 $4
    !insertmacro DrawIn 0 0 $8 $9 $3 0x825 ; centre
  ${EndIf}

  ; The focus ring, only when the keyboard is in use
  IntOp $1 $R0 & ${CDIS_FOCUS}
  IntOp $2 $R0 & ${CDIS_SHOWKEYBOARDCUES}
  ${If} $1 <> 0
  ${AndIf} $2 <> 0
    ${If} $EvHwnd = $Check ; around the box only
      ${Px} $2 18
      IntOp $3 $9 - $2
      IntOp $3 $3 / 2
      !insertmacro Round 0 $3 $2 $2 4 "" 0xFFFF6A2B
    ${Else}
      ${Px} $3 3
      IntOp $4 $8 - $3
      IntOp $4 $4 - $3
      IntOp $6 $9 - $3
      IntOp $6 $6 - $3
      !insertmacro Round $3 $3 $4 $6 6 "" 0xFFFF6A2B
    ${EndIf}
  ${EndIf}

  Pop $R6
  System::Call 'gdi32::SelectObject(p r5, p R6)'
  System::Call 'gdiplus::GdipDeleteGraphics(p R1)'
  System::Store L
  ${NSD_Return} ${CDRF_SKIPDEFAULT}
FunctionEnd

Function ${un}OnNext
  Pop $0
  SendMessage $HWNDPARENT ${WM_OUTER_NEXT} 1 0
FunctionEnd

Function ${un}OnClose
  Pop $0
  SendMessage $HWNDPARENT ${WM_CLOSE} 0 0
FunctionEnd

; X and Esc on the last page: a normal end with exit code 0
Function ${un}OnCloseWindow
  ${If} $Finished = 1
    SendMessage $HWNDPARENT ${WM_OUTER_NEXT} 1 0
    Abort
  ${EndIf}
FunctionEnd

; Is the folder $0 a link to another one (junction, symbolic link, mounted drive)? $0 = 1 or 0. A folder in OneDrive is a
; reparse point too, but no link: the tag tells them apart, like IsReparseTagNameSurrogate.
Function ${un}IsLink
  Push $1
  Push $2
  System::Alloc 592 ; WIN32_FIND_DATAW: attributes, 32 bytes, tag
  Pop $1
  System::Call 'kernel32::FindFirstFileW(w r0, p r1) p .r2'
  StrCpy $0 0
  ${If} $2 P<> -1
    System::Call 'kernel32::FindClose(p r2)'
    System::Call '*$1(i .r0, &v32, i .r2)'
    IntOp $0 $0 & 0x400 ; FILE_ATTRIBUTE_REPARSE_POINT
    IntOp $2 $2 & 0x20000000
    ${If} $0 <> 0
    ${AndIf} $2 <> 0
      StrCpy $0 1
    ${Else}
      StrCpy $0 0
    ${EndIf}
  ${EndIf}
  System::Free $1
  Pop $2
  Pop $1
FunctionEnd

; Remove the installation folder when it is empty. Not when it is a link: RMDir removes a link whatever is behind it,
; and nobody would find the records there again.
Function ${un}DropFolder
  SetOutPath $TEMP
  StrCpy $0 $INSTDIR
  Call ${un}IsLink
  ${If} $0 = 0
    RMDir "$INSTDIR"
  ${EndIf}
FunctionEnd

; ---- the program that may be running

; Who has the exe open: $TaiRuns, $TaiList and $OtherName.
Function ${un}FindUsers
  System::Store S
  StrCpy $TaiRuns -1
  StrCpy $OtherName ""
  ${If} $TaiList P= 0
    System::Alloc 384 ; for 32 of them
    Pop $TaiList
  ${EndIf}
  !insertmacro RestartManager_StartSession $RestartManagerSession
  ${If} $RestartManagerSession != ""
    !insertmacro RestartManager_RegisterFile $RestartManagerSession "$INSTDIR\${EXE}"
    ${If} $0 = 0
      ; 32 RM_PROCESS_INFO of 668 bytes: process id, start time, name of the program, ...
      System::Alloc 21376
      Pop $1
      System::Call 'RSTRTMGR::RmGetList(i $RestartManagerSession, *i .r9, *i 32 r2, p r1, *i .r9) i .r0'
      ${If} $0 = 0
        StrCpy $TaiRuns 0
        StrCpy $3 $1
        StrLen $9 "\${EXE}"
        IntOp $9 0 - $9
        ${DoWhile} $2 > 0
          System::Call '*$3(i .r4, i .R1, i .R2, &w256 .r5)'
          StrCpy $R3 0
          StrCpy $7 ""
          ; PROCESS_QUERY_LIMITED_INFORMATION
          System::Call 'kernel32::OpenProcess(i 0x1000, i 0, i r4) p .r6'
          ${If} $6 P<> 0
            System::Call 'kernel32::QueryFullProcessImageNameW(p r6, i 0, w .r7, *i ${NSIS_MAX_STRLEN}) i .r8'
            System::Call 'kernel32::CloseHandle(p r6)'
          ${EndIf}
          StrCpy $8 $7 "" $9
          ${If} $8 == "\${EXE}"
            StrCpy $R3 1
          ${ElseIf} $7 == ""
          ${AndIf} $5 == "${PRODUCTNAME}" ; of another user
            StrCpy $R3 1
          ${ElseIf} $OtherName == ""
            StrCpy $OtherName $5
          ${EndIf}
          ${If} $R3 = 1
            IntOp $R3 $TaiRuns * 12
            IntPtrOp $R3 $TaiList + $R3
            System::Call '*$R3(i r4, i R1, i R2)'
            IntOp $TaiRuns $TaiRuns + 1
          ${EndIf}
          IntOp $3 $3 + 668
          IntOp $2 $2 - 1
        ${Loop}
      ${EndIf}
      System::Free $1
    ${EndIf}
    !insertmacro RestartManager_EndSession $RestartManagerSession
  ${EndIf}
  System::Store L
FunctionEnd

; $0 is 1 when Tai itself runs: it has the mutex of the single-instance plugin. Its other processes answer AI tools.
Function ${un}TaiIsOn
  Push $1
  ; SYNCHRONIZE
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "${BUNDLEID}-sim") p .r0 ?e'
  Pop $1
  ${If} $0 P<> 0
    System::Call 'kernel32::CloseHandle(p r0)'
    StrCpy $0 1
  ${ElseIf} $1 = 5 ; access denied: a Tai with more rights
    StrCpy $0 1
  ${Else}
    StrCpy $0 0
  ${EndIf}
  Pop $1
FunctionEnd

; Wait up to $0 tenths of a second until the exe can be written; $0 is 1 when it can.
Function ${un}WaitFree
  Push $1
  Push $2
  StrCpy $1 $0
  StrCpy $0 0
  ${Do}
    ${If} ${FileExists} "$INSTDIR\${EXE}"
      ClearErrors
      FileOpen $2 "$INSTDIR\${EXE}" a
      ${IfNot} ${Errors}
        FileClose $2
        StrCpy $0 1
      ${EndIf}
    ${Else}
      StrCpy $0 1
    ${EndIf}
    ${IfThen} $0 = 1 ${|} ${ExitDo} ${|}
    IntOp $1 $1 - 1
    ${IfThen} $1 <= 0 ${|} ${ExitDo} ${|}
    Sleep 100
  ${Loop}
  ClearErrors
  Pop $2
  Pop $1
FunctionEnd

; Ask the processes in $TaiList to end, as Windows does when it shuts down; one that does not answer is ended. The stock
; CheckIfAppIsRunning registers the file instead and so ends every program that has it open, also one that only reads it.
; $Reason says why when Windows does not allow it.
Function ${un}EndTai
  System::Store S
  !insertmacro RestartManager_StartSession $RestartManagerSession
  ${If} $RestartManagerSession != ""
    System::Call 'RSTRTMGR::RmRegisterResources(i $RestartManagerSession, i 0, p 0, i $TaiRuns, p $TaiList, i 0, p 0) i .r0'
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmGetList(i $RestartManagerSession, *i .r1, *i 0 r2, p 0, *i .r3) i .r0'
      IntOp $3 $3 & ${RmRebootReasonPermissionDenied}
      ${If} $3 <> 0 ; a Tai with more rights, or of another user
        nsis_tauri_utils::StrReplace "$(noPermissionToCloseApp)" "{{product_name}}" "${PRODUCTNAME}"
        Pop $Reason
      ${Else}
        System::Call 'RSTRTMGR::RmShutdown(i $RestartManagerSession, i ${RmForceShutdown}, p 0) i .r0'
      ${EndIf}
    ${EndIf}
    !insertmacro RestartManager_EndSession $RestartManagerSession
  ${EndIf}
  System::Store L
FunctionEnd

; $Reason for an exe that cannot be replaced: who has it open.
Function ${un}WhyInUse
  Call ${un}FindUsers
  StrCpy $Reason "$(ui_closeFirst)"
  ${If} $TaiRuns = 0
    StrCpy $Reason "$(ui_writeFailed)"
    ${IfThen} $OtherName != "" ${|} StrCpy $Reason "$(ui_exeUsed)" ${|}
  ${EndIf}
FunctionEnd

; Close Tai, or stop here when the exe stays in use. Called from the sections.
Function ${un}CloseTai
  StrCpy $Reason ""
  StrCpy $WasRunning 0
  ${IfNot} ${FileExists} "$INSTDIR\${EXE}"
    Return
  ${EndIf}
  SetFileAttributes "$INSTDIR\${EXE}" NORMAL
  Call ${un}FindUsers
  ${If} $TaiRuns > 0
    Call ${un}TaiIsOn
    StrCpy $WasRunning $0
    SetDetailsPrint textonly
    DetailPrint "$(ui_closing)"
    SetDetailsPrint none
  ${EndIf}
  ; Tai ends by itself when it has started this setup
  StrCpy $0 1
  ${IfThen} $UpdateMode = 1 ${|} StrCpy $0 100 ${|}
  Call ${un}WaitFree
  ${IfThen} $0 = 1 ${|} Return ${|}

  ; Another program that has the file open is not closed
  Call ${un}FindUsers
  ${If} $TaiRuns > 0
    Call ${un}EndTai
    ${IfThen} $Reason != "" ${|} Abort ${|}
  ${EndIf}
  StrCpy $0 50
  Call ${un}WaitFree
  ${IfThen} $0 = 1 ${|} Return ${|}
  Call ${un}WhyInUse
  Abort
FunctionEnd

Function ${un}StartInTray
  nsis_tauri_utils::RunAsUser "$INSTDIR\${EXE}" "--selfStart"
  Pop $0
FunctionEnd

; After a failure: start the Tai that was closed for this. Never while one runs, as it could be one that may not be
; closed; two would record into the same database.
Function ${un}StartTaiAgain
  ${IfNot} ${FileExists} "$INSTDIR\${EXE}"
    Return
  ${EndIf}
  ${If} $WasRunning = 1
  ${OrIf} $FromTai = 1
    ; It may still be on its way out
    StrCpy $1 5
    ${IfThen} $FromTai = 1 ${|} StrCpy $1 50 ${|}
    ${Do}
      Call ${un}TaiIsOn
      ${If} $0 = 0
      ${OrIf} $1 <= 0
        ${ExitDo}
      ${EndIf}
      IntOp $1 $1 - 1
      Sleep 100
    ${Loop}
    ${If} $0 = 0
      Call ${un}StartInTray
    ${EndIf}
  ${EndIf}
FunctionEnd

; ---- progress and failure

; The page of NSIS: its dialog fills the window, its text and its bar stay
Function ${un}ShowProgress
  StrCpy $Windowed 1
  SetAutoClose true ; "AutoCloseWindow" is for the setup only
  FindWindow $Dialog "#32770" "" $HWNDPARENT
  !insertmacro Ink $Dialog 0x09090B 0xFAFAFA
  ${Place} 0 0 ${WIN_W} ${WIN_H}
  System::Call 'user32::SetWindowPos(p $Dialog, p 0, i 0, i 0, i $CX, i $CY, i 0x14)'
  GetDlgItem $Ctl $Dialog 1031 ; its icon
  ShowWindow $Ctl 0

  ${Place} 194 36 72 72
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i ${DEFAULT_STYLES}|${SS_ICON}, i $X, i $Y, i $CX, i $CY, p $Dialog, p 0, p 0, p 0) p .s'
  Pop $Ctl
  ${InkText}
  !insertmacro Logo
  !if "${un}" == ""
    StrCpy $R5 "$(ui_installing)"
    ${IfThen} $Mode == "update" ${|} StrCpy $R5 "$(ui_updating)" ${|}
  !else
    StrCpy $R5 "$(ui_removing)"
  !endif
  ${Place} 20 122 420 34
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w R5, i ${DEFAULT_STYLES}|${SS_CENTER}, i $X, i $Y, i $CX, i $CY, p $Dialog, p 0, p 0, p 0) p .s'
  Pop $Ctl
  SendMessage $Ctl ${WM_SETFONT} $FontTitle 0
  ${InkText}

  GetDlgItem $Ctl $Dialog 1006 ; what goes on
  ${NSD_RemoveStyle} $Ctl 0x1F
  ${NSD_AddStyle} $Ctl ${SS_CENTER}
  ${Place} 20 256 420 24
  System::Call 'user32::SetWindowPos(p $Ctl, p 0, i $X, i $Y, i $CX, i $CY, i 0x34)'
  SendMessage $Ctl ${WM_SETFONT} $FontSmall 0
  ${InkMuted}

  GetDlgItem $Ctl $Dialog 1004 ; the bar
  ${If} $Plain = 1
    ${Place} 40 230 380 12
    System::Call 'user32::SetWindowPos(p $Ctl, p 0, i $X, i $Y, i $CX, i $CY, i 0x34)'
  ${Else}
    ${NSD_RemoveStyle} $Ctl ${WS_BORDER}
    ${NSD_RemoveExStyle} $Ctl ${WS_EX_STATICEDGE}
    System::Call 'uxtheme::SetWindowTheme(p $Ctl, w " ", w " ")'
    ; 1 px larger on each side: an edge that is still drawn lies outside the region
    ${Place} 40 234 380 6
    IntOp $0 $X - 1
    IntOp $1 $Y - 1
    IntOp $2 $CX + 2
    IntOp $3 $CY + 2
    System::Call 'user32::SetWindowPos(p $Ctl, p 0, i r0, i r1, i r2, i r3, i 0x34)'
    System::Call 'gdi32::CreateRoundRectRgn(i 1, i 1, i r2, i r3, i $CY, i $CY) p .r4'
    System::Call 'user32::SetWindowRgn(p $Ctl, p r4, i 1)'
    SendMessage $Ctl ${PBM_SETBARCOLOR} 0 0x2B6AFF
    StrCpy $0 0xF5F4F4
    ${IfThen} $Dark = 1 ${|} StrCpy $0 0x2A2727 ${|}
    SendMessage $Ctl ${PBM_SETBKCOLOR} 0 $0
  ${EndIf}
FunctionEnd

; After a failure this page is replaced by an own one. NSIS would keep the progress page and offer its own button.
Function ${un}LeaveProgress
  ${IfNot} ${Abort}
    Return
  ${EndIf}
  SetSilent normal ; see PutFiles
  ${If} $Reason == ""
    GetDlgItem $0 $Dialog 1006
    ${NSD_GetText} $0 $Reason
  ${EndIf}
  Call ${un}AfterFailure

  !insertmacro OpenPage
  !if "${un}" == ""
    !insertmacro Label 20 122 420 34 $FontTitle "$(ui_failTitle)" ${SS_CENTER}
    ${InkText}
    ${If} $HadExe = 1
      StrCpy $Reason "$Reason$\r$\n$\r$\n$(ui_unchanged)"
    ${EndIf}
  !else
    !insertmacro Label 20 122 420 34 $FontTitle "$(ui_failRemove)" ${SS_CENTER}
    ${InkText}
  !endif
  !insertmacro Label 40 168 380 140 $FontBody "$Reason" ${SS_CENTER}
  ${InkMuted}
  !insertmacro Button $BtnMain 40 336 380 "$(ui_close)" OnClose
  !insertmacro FocusOn $BtnMain
  ; NSIS lets the window be closed only on the page after this one
  GetDlgItem $0 $HWNDPARENT 2
  EnableWindow $0 1
  System::Call 'user32::GetSystemMenu(p $HWNDPARENT, i 0) p .r0'
  System::Call 'user32::EnableMenuItem(p r0, i 0xF060, i 0)'
  System::Call 'user32::MessageBeep(i 0x30)'
  nsDialogs::Show
  Abort
FunctionEnd

!macroend

!insertmacro Both ""
!insertmacro Both "un."

; ---- setup ------------------------------------------------------------------------------------------------------

Function .onGUIEnd
  ; Variables of the stock CheckIfAppIsRunning, which EndTai replaces: named once, or makensis warns
  StrCpy $AppRunningMessage ""
  StrCpy $AppRunningPrompt ""
  StrCpy $FailedToKillAppMessage ""
  System::Call 'gdiplus::GdiplusShutdown(p $GdiToken)'
FunctionEnd
Function un.onGUIEnd
  System::Call 'gdiplus::GdiplusShutdown(p $GdiToken)'
FunctionEnd

; Called from .onInit when the folder is known. Tai waits for the file before it ends, so this comes first.
Function TellTai
  ${If} $UpdateMode = 1
  ${AndIf} ${FileExists} "$INSTDIR\Data\update-tmp\*.*"
    FileOpen $0 "$INSTDIR\Data\update-tmp\setup-started" w
    FileClose $0
    StrCpy $FromTai 1
  ${EndIf}
FunctionEnd

; Tai 1.x keeps its data under the same names: never install into its folder, but into one of our own in it.
Function LeaveOldTai
  ${Do}
    ${If} ${FileExists} "$INSTDIR\${EXE}"
    ${OrIfNot} ${FileExists} "$INSTDIR\${PRODUCTNAME}.exe"
      ${ExitDo}
    ${EndIf}
    StrCpy $INSTDIR "$INSTDIR\${PRODUCTNAME}"
  ${Loop}
FunctionEnd

; The folder of an installation that was removed while its records stayed. It is taken as it is, also with a 1.x in it:
; this version has recorded there.
Function FindOldRecords
  ReadRegStr $0 SHCTX "${MANUPRODUCTKEY}" ""
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\Data\data.db"
    StrCpy $INSTDIR $0
  ${Else}
    Call LeaveOldTai
  ${EndIf}
FunctionEnd

; $HadExe and $ExistingVersion of the program in $INSTDIR, $HadRemover
Function ReadExisting
  StrCpy $HadExe 0
  StrCpy $ExistingVersion ""
  StrCpy $HadRemover 0
  ${IfThen} ${FileExists} "$INSTDIR\uninstall.exe" ${|} StrCpy $HadRemover 1 ${|}
  ${IfNot} ${FileExists} "$INSTDIR\${EXE}"
    Return
  ${EndIf}
  StrCpy $HadExe 1
  ClearErrors
  GetDLLVersion "$INSTDIR\${EXE}" $0 $1
  ${IfNot} ${Errors}
    IntOp $2 $0 >> 16
    IntOp $2 $2 & 0xFFFF
    IntOp $3 $0 & 0xFFFF
    IntOp $4 $1 >> 16
    IntOp $4 $4 & 0xFFFF
    StrCpy $ExistingVersion "$2.$3.$4"
  ${Else} ; a damaged program
    ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${EndIf}
FunctionEnd

Function DetectExisting
  StrCpy $ExistingVersionKind ""
  StrCpy $WixUninstallKey ""
  StrCpy $Mode "install"
  StrCpy $WantDesktop 0
  Call ReadExisting
  ${If} $HadExe = 1
    StrCpy $Mode "update"
    ${If} $ExistingVersion != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion
      Pop $VersionCompareResult
      ${If} $VersionCompareResult = 0
        StrCpy $Mode "same"
      ${ElseIf} $VersionCompareResult = -1
        StrCpy $Mode "newer"
      ${EndIf}
    ${EndIf}
    ; A shortcut that was deleted does not come back with a new version
    ${IfThen} $Mode != "same" ${|} StrCpy $NoShortcutMode 1 ${|}
  ${EndIf}
FunctionEnd

; The line below the folder
!macro SetHint text light dark
  !insertmacro Ink $Hint ${light} ${dark}
  SendMessage $Hint ${WM_SETTEXT} 0 "STR:${text}"
  System::Call 'user32::InvalidateRect(p $Hint, p 0, i 1)'
!macroend

Function ShowHint
  StrCpy $0 ""
  ${If} $HadExe = 1
  ${AndIf} $ExistingVersion != ""
    StrCpy $0 "$(ui_folderHas)"
  ${ElseIf} ${FileExists} "$INSTDIR\Data\data.db"
    StrCpy $0 "$(ui_recordsHere)"
  ${EndIf}
  !insertmacro SetHint $0 0x71717A 0xA1A1AA
FunctionEnd

Function PageStart
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  !define un ""
  !insertmacro OpenPage
  ${If} $Mode == "install"
    !insertmacro Heading "${PRODUCTNAME}" "$(ui_tagline)"
    !insertmacro Control $RowFolder 0 40 206 380 44 $FontSmall "$(ui_folder) $INSTDIR"
    ${NSD_OnClick} $RowFolder OnFolder
    !insertmacro Label 40 256 380 20 $FontSmall "" ${SS_CENTER}
    StrCpy $Hint $Ctl
    Call ShowHint
    ${If} $NoShortcutMode <> 1
      !insertmacro Control $Check ${BS_AUTOCHECKBOX} 40 286 380 24 $FontSmall "$(ui_desktopBox)"
      SendMessage $Check ${BM_SETCHECK} 1 0
    ${EndIf}
    !insertmacro Button $BtnMain 40 336 380 "$(ui_install)" OnInstall
  ${ElseIf} $Mode == "newer"
    !insertmacro Heading "$(ui_newerTitle)" "$ExistingVersion  →  ${VERSION}"
    !insertmacro Button $BtnSecond 40 280 380 "$(ui_older)" OnNext
    !insertmacro Button $BtnMain 40 336 380 "$(ui_cancel)" OnClose
  ${Else}
    Call FindUsers
    Call TaiIsOn
    ${If} $0 = 1
    ${AndIf} $TaiRuns > 0
      StrCpy $0 "$(ui_keptClosed)"
    ${Else}
      StrCpy $0 "$(ui_kept)"
    ${EndIf}
    ${If} $Mode == "same"
      StrCpy $WantDesktop 1
      !insertmacro Heading "$(ui_sameTitle)" "$0"
      !insertmacro Button $BtnMain 40 336 380 "$(ui_reinstall)" OnNext
    ${Else}
      ${If} $ExistingVersion != ""
        StrCpy $0 "$ExistingVersion  →  ${VERSION}$\r$\n$0"
      ${EndIf}
      !insertmacro Heading "$(ui_updateTitle)" "$0"
      !insertmacro Button $BtnMain 40 336 380 "$(ui_update)" OnNext
    ${EndIf}
  ${EndIf}
  !insertmacro FocusOn $BtnMain
  !undef un
  nsDialogs::Show
FunctionEnd

Function OnInstall
  Pop $0
  ${If} $Check <> 0
    SendMessage $Check ${BM_GETCHECK} 0 0 $WantDesktop
  ${EndIf}
  ClearErrors
  CreateDirectory "$INSTDIR"
  FileOpen $0 "$INSTDIR\~setup.tmp" w
  ${If} ${Errors}
    !insertmacro SetHint "$(ui_notWritable)" 0xDC2626 0xF87171
    Return
  ${EndIf}
  FileClose $0
  Delete "$INSTDIR\~setup.tmp"
  SendMessage $HWNDPARENT ${WM_OUTER_NEXT} 1 0
FunctionEnd

; $0 = the folder picked in the dialog of the Explorer, or empty. Windows shows that dialog; nsDialogs only has the
; old tree.
Function PickFolder
  StrCpy $0 ""
  System::Call 'ole32::CoCreateInstance(g "{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}", p 0, i 1, g "{D57C7288-D4AD-4768-BE02-9D969532D960}", *p .r1) i .r2'
  ${If} $2 <> 0
    nsDialogs::SelectFolderDialog "$(ui_pickFolder)" "$INSTDIR"
    Pop $0
    ${IfThen} $0 == error ${|} StrCpy $0 "" ${|}
    Return
  ${EndIf}
  System::Call '$1->9(i 0x868) i' ; IFileDialog::SetOptions: folders, of the file system, that exist, no change of the current one
  System::Call '$1->17(w "$(ui_pickFolder)") i' ; SetTitle
  ; Begin in the next folder above that exists
  StrCpy $3 $INSTDIR
  ${DoUntil} ${FileExists} "$3\*.*"
    ${GetParent} $3 $4
    ${IfThen} $4 == "" ${|} ${ExitDo} ${|}
    StrCpy $3 $4
  ${Loop}
  System::Call 'shell32::SHCreateItemFromParsingName(w r3, p 0, g "${IID_IShellItem}", *p .r4) i .r2'
  ${If} $2 = 0
    System::Call '$1->12(p r4) i' ; SetFolder
    System::Call '$4->2() i'
  ${EndIf}
  System::Call '$1->3(p $HWNDPARENT) i .r2' ; Show
  ${If} $2 = 0
    System::Call '$1->20(*p .r4) i .r2' ; GetResult
    ${If} $2 = 0
      System::Call '$4->5(i 0x80058000, *p .r5) i .r2' ; GetDisplayName: SIGDN_FILESYSPATH
      ${If} $2 = 0
        System::Call 'kernel32::lstrcpynW(w .r0, p r5, i ${NSIS_MAX_STRLEN})'
        System::Call 'ole32::CoTaskMemFree(p r5)'
      ${EndIf}
      System::Call '$4->2() i'
    ${EndIf}
  ${EndIf}
  System::Call '$1->2() i'
FunctionEnd

Function OnFolder
  Pop $0
  Call PickFolder
  ${IfThen} $0 == "" ${|} Return ${|}
  StrCpy $1 $0 1 -1
  ${IfThen} $1 == "\" ${|} StrCpy $0 $0 -1 ${|} ; "D:\"
  ; A folder of 2.x is taken as it is, and one with the right name. Everything else gets a folder of its own.
  ${GetFileName} $0 $1
  StrCpy $INSTDIR $0
  ${IfNot} ${FileExists} "$0\${EXE}"
  ${AndIfNot} ${FileExists} "$0\Data\data.db"
  ${AndIf} $1 != "${PRODUCTNAME}"
    StrCpy $INSTDIR "$0\${PRODUCTNAME}"
  ${EndIf}
  Call LeaveOldTai
  Call ReadExisting
  Call ShowHint
  SendMessage $RowFolder ${WM_SETTEXT} 0 "STR:$(ui_folder) $INSTDIR"
  System::Call 'user32::InvalidateRect(p $RowFolder, p 0, i 1)'
FunctionEnd

; A handle that keeps others from changing or deleting the file, after everything is on the disk. $0 = 0 on failure.
Function LockAndFlush
  Exch $1
  Push $2
  StrCpy $2 30 ; antivirus programs look at a new file first
  ${Do}
    ; GENERIC_WRITE, FILE_SHARE_READ, OPEN_EXISTING
    System::Call 'kernel32::CreateFileW(w r1, i 0x40000000, i 1, p 0, i 3, i 0, p 0) p .r0'
    IntOp $2 $2 - 1
    ${If} $0 P<> -1
    ${OrIf} $2 <= 0
      ${ExitDo}
    ${EndIf}
    Sleep 100
  ${Loop}
  ${If} $0 P= -1
    StrCpy $0 0
  ${Else}
    System::Call 'kernel32::FlushFileBuffers(p r0) i .r2'
    ${If} $2 = 0
      System::Call 'kernel32::CloseHandle(p r0)'
      StrCpy $0 0
    ${EndIf}
  ${EndIf}
  Pop $2
  Pop $1
FunctionEnd

; Put $1 in the place of $2 in one step, $0 = 1 when it worked. MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH
Function Swap
  StrCpy $3 30
  ${Do}
    System::Call 'kernel32::MoveFileExW(w "$INSTDIR\$1", w "$INSTDIR\$2", i 9) i .r0'
    IntOp $3 $3 - 1
    ${If} $0 <> 0
    ${OrIf} $3 <= 0
      ${ExitDo}
    ${EndIf}
    Sleep 100
  ${Loop}
FunctionEnd

; Instead of the stock "File": until the last step the old program stays as it is, whatever goes wrong. Tai is closed
; after everything is written.
!macro PutFiles
  SetDetailsPrint textonly
  DetailPrint "$(ui_copying)"
  SetDetailsPrint none
  IntOp $NeedMb ${ESTIMATEDSIZE} / 1024
  IntOp $NeedMb $NeedMb + 8
  System::Call 'kernel32::GetDiskFreeSpaceExW(w "$INSTDIR", *l .r1, p 0, p 0) i .r0'
  ${If} $0 <> 0
    System::Int64Op $1 / 1048576
    Pop $1
    ${If} $1 < $NeedMb
      StrCpy $Reason "$(ui_diskFull)"
      Abort
    ${EndIf}
  ${EndIf}

  StrCpy $Reason "$(ui_writeFailed)"
  ; Silent: NSIS would show a message box of its own. When it stops here, LeaveProgress sets this back.
  SetSilent silent
  ; Tai cleans up such a file some time after its start. A handle that does not share deleting keeps it there, already
  ; while "File" writes: GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, CREATE_ALWAYS
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\${NEW_EXE}", i 0x80000000, i 3, p 0, i 2, i 0, p 0) p .s'
  Pop $NewExe
  ${IfThen} $NewExe P= -1 ${|} StrCpy $NewExe "" ${|}
  File "/oname=${NEW_EXE}" "${MAINBINARYSRCPATH}"
  Push "$INSTDIR\${NEW_EXE}"
  Call LockAndFlush
  ${IfThen} $0 = 0 ${|} Abort ${|}
  ${If} $NewExe != ""
    System::Call 'kernel32::CloseHandle(p $NewExe)'
  ${EndIf}
  StrCpy $NewExe $0
  ClearErrors
  WriteUninstaller "$INSTDIR\${NEW_UNINSTALLER}"
  ${IfThen} ${Errors} ${|} Abort ${|}
  ${IfThen} $Windowed = 1 ${|} SetSilent normal ${|}
  Push "$INSTDIR\${NEW_UNINSTALLER}"
  Call LockAndFlush
  ${IfThen} $0 = 0 ${|} Abort ${|}
  System::Call 'kernel32::CloseHandle(p r0)'

  Call CloseTai

  SetDetailsPrint textonly
  DetailPrint "$(ui_copying)"
  SetDetailsPrint none
  StrCpy $Reason "$(ui_writeFailed)"
  StrCpy $1 "${NEW_UNINSTALLER}"
  StrCpy $2 "uninstall.exe"
  Call Swap
  ${IfThen} $0 = 0 ${|} Abort ${|}
  StrCpy $1 "${NEW_EXE}"
  StrCpy $2 "${EXE}"
  ; Not earlier: without the handle others can delete the file
  System::Call 'kernel32::CloseHandle(p $NewExe)'
  StrCpy $NewExe ""
  Call Swap
  ${If} $0 = 0
    ; A program that lets others write to the file is in the way only here
    ${If} ${FileExists} "$INSTDIR\${EXE}"
      Call WhyInUse
    ${EndIf}
    Abort
  ${EndIf}
  StrCpy $Reason ""
!macroend

Function AfterFailure
  ${If} $NewExe != ""
    System::Call 'kernel32::CloseHandle(p $NewExe)'
    StrCpy $NewExe ""
  ${EndIf}
  Delete "$INSTDIR\${NEW_EXE}"
  Delete "$INSTDIR\${NEW_UNINSTALLER}"
  ${IfNot} ${FileExists} "$INSTDIR\${EXE}"
    ; One that was there belongs to an installation without its program: Windows still lists it
    ${IfThen} $HadRemover <> 1 ${|} Delete "$INSTDIR\uninstall.exe" ${|}
    Call DropFolder
  ${EndIf}
  Call StartTaiAgain
FunctionEnd

; With a window NSIS calls this only when the user closes it; LeaveProgress has done it by then.
Function .onInstFailed
  ${If} $Windowed <> 1
    Call AfterFailure
    ${If} $Reason != ""
      !insertmacro WriteErrorToConsole "$Reason$\n"
    ${EndIf}
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_POSTINSTALL
  ${If} $WantDesktop = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  ; Record again at once, not after the last page. With /R the template starts Tai at the end, but only without pages.
  StrCpy $0 $WasRunning
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetParameters} $InstallerArgs
    ClearErrors
    ${GetOptions} $InstallerArgs "/R" $1
    ${IfNot} ${Errors}
      StrCpy $0 0
    ${EndIf}
    ClearErrors
  ${EndIf}
  ${If} $0 = 1
    Call StartInTray
  ${EndIf}
!macroend

Function PageDone
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  StrCpy $Finished 1
  !define un ""
  !insertmacro OpenPage
  StrCpy $0 "$(ui_doneTitle)"
  ${If} $Mode == "update"
    StrCpy $0 "$(ui_updatedTitle)"
  ${ElseIf} $Mode == "newer"
    StrCpy $0 "$(ui_olderTitle)"
  ${EndIf}
  StrCpy $1 "$(ui_doneText)"
  ${IfThen} $WasRunning = 1 ${|} StrCpy $1 "$(ui_againText)" ${|}
  !insertmacro Heading "$0" "$1"
  !insertmacro Button $BtnSecond 40 336 184 "$(ui_close)" OnNext
  !insertmacro Button $BtnMain 236 336 184 "$(ui_open)" OnOpen
  !insertmacro FocusOn $BtnMain
  !undef un
  nsDialogs::Show
FunctionEnd

Function OnOpen
  Pop $0
  ; A Tai that runs already has to bring its window to the front
  System::Call 'user32::AllowSetForegroundWindow(i -1)'
  nsis_tauri_utils::RunAsUser "$INSTDIR\${EXE}" "--show"
  Pop $0
  SendMessage $HWNDPARENT ${WM_OUTER_NEXT} 1 0
FunctionEnd

; ---- uninstaller ------------------------------------------------------------------------------------------------

Function un.PageStart
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  !define un "un."
  !insertmacro OpenPage
  StrCpy $Danger 1
  !insertmacro Heading "$(ui_removeTitle)" "$(ui_removeText)"
  !insertmacro Control $Check ${BS_AUTOCHECKBOX} 40 286 380 24 $FontSmall "$(ui_removeBox)"
  ${If} $DeleteAppDataCheckboxState = 1 ; /DELETEAPPDATA
    SendMessage $Check ${BM_SETCHECK} 1 0
  ${EndIf}
  !insertmacro Button $BtnSecond 40 336 184 "$(ui_cancel)" OnClose
  !insertmacro Button $BtnMain 236 336 184 "$(ui_remove)" OnRemove
  !insertmacro FocusOn $BtnSecond
  !undef un
  nsDialogs::Show
FunctionEnd

Function un.OnRemove
  Pop $0
  SendMessage $Check ${BM_GETCHECK} 0 0 $DeleteAppDataCheckboxState
  SendMessage $HWNDPARENT ${WM_OUTER_NEXT} 1 0
FunctionEnd

; uninstall.exe starts a copy of itself in the temporary folder, which is what runs here, and then ends. On a busy PC that
; takes longer than the copy needs to get this far, and a file that runs cannot be deleted.
Function un.DropRemover
  Push $0
  StrCpy $0 50
  ${IfThen} $EXEPATH == "$INSTDIR\uninstall.exe" ${|} StrCpy $0 1 ${|} ; started with "_?=": no copy, this is the file itself
  ${Do}
    ClearErrors
    Delete "$INSTDIR\uninstall.exe"
    IntOp $0 $0 - 1
    ${IfNot} ${Errors}
    ${OrIf} $0 <= 0
      ${ExitDo}
    ${EndIf}
    Sleep 100
  ${Loop}
  ClearErrors
  Pop $0
FunctionEnd

Function un.AfterFailure
  Call un.StartTaiAgain
FunctionEnd

Function un.onUninstFailed
  ${If} $Windowed <> 1
    Call un.AfterFailure
    ${If} $Reason != ""
      !insertmacro WriteErrorToConsole "$Reason$\n"
    ${EndIf}
  ${EndIf}
FunctionEnd

; Delete the file or folder on the stack. Of a link to another folder only the link goes, what it points to stays;
; RMDir /r would empty that folder too.
Function un.Drop
  Exch $R0
  Push $R1
  Push $R2
  System::Call 'kernel32::GetFileAttributesW(w R0) i .R1'
  ${If} $R1 <> -1
    IntOp $R2 $R1 & 0x10 ; FILE_ATTRIBUTE_DIRECTORY
    ${If} $R2 = 0
      Delete "$R0"
    ${Else}
      StrCpy $0 $R0
      Call un.IsLink
      ${If} $0 = 1
        ClearErrors
        RMDir "$R0"
        ${IfNot} ${Errors}
          StrCpy $Unlinked 1
        ${EndIf}
      ${Else}
        FindFirst $R1 $R2 "$R0\*.*"
        ${DoWhile} $R2 != ""
          ${If} $R2 != "."
          ${AndIf} $R2 != ".."
            Push "$R0\$R2"
            Call un.Drop
          ${EndIf}
          FindNext $R1 $R2
        ${Loop}
        FindClose $R1
        RMDir "$R0"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

!macro DropData name
  Push "$INSTDIR\${name}"
  Call un.Drop
!macroend
!macro LookForData name
  ${If} ${FileExists} "$INSTDIR\${name}"
    StrCpy $Left 1
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  SetDetailsPrint textonly
  DetailPrint "$(ui_deleting)"
  SetDetailsPrint none
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\${NEW_EXE}"
  Delete "$INSTDIR\${NEW_UNINSTALLER}"
  ; Left by an update of a portable copy (update_get.rs). Not .old.exe: that may be a copy the user keeps.
  Delete "$INSTDIR\${MAINBINARYNAME}.update-new.exe"
  Delete "$INSTDIR\${MAINBINARYNAME}.update-old.exe"
  ; Only what Tai has made. The folder may hold files of others: never RMDir /r on it.
  StrCpy $Unlinked 0
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    !insertmacro DropData "Data"
    !insertmacro DropData "AppIcons"
    !insertmacro DropData "WebFavicons"
    !insertmacro DropData "Log"
  ${EndIf}
  Call un.DropFolder
  StrCpy $Left 0
  !insertmacro LookForData "Data"
  !insertmacro LookForData "AppIcons"
  !insertmacro LookForData "WebFavicons"
  !insertmacro LookForData "Log"
!macroend

Function un.PageDone
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  StrCpy $Finished 1
  !define un "un."
  !insertmacro OpenPage
  StrCpy $1 ""
  ${If} $Left = 1
    StrCpy $1 "$(ui_goneKept)"
    ${IfThen} $DeleteAppDataCheckboxState = 1 ${|} StrCpy $1 "$(ui_goneSome)" ${|}
  ${ElseIf} $DeleteAppDataCheckboxState = 1
    StrCpy $1 "$(ui_goneAll)"
    ${IfThen} $Unlinked = 1 ${|} StrCpy $1 "$(ui_goneLinks)" ${|}
  ${EndIf}
  !insertmacro Heading "$(ui_goneTitle)" "$1"
  ${If} $Left = 1
    ; The label of the text gets one line, it would hide the folder below it
    ${Place} 20 160 420 22
    System::Call 'user32::SetWindowPos(p $Ctl, p 0, i $X, i $Y, i $CX, i $CY, i 0x14)'
    !insertmacro Label 20 182 420 22 $FontBody "$INSTDIR" 0x8001 ; SS_CENTER, SS_PATHELLIPSIS
    ${InkText}
    ${If} $Unlinked = 1
      !insertmacro Label 20 214 420 44 $FontBody "$(ui_goneLinks)" ${SS_CENTER}
      ${InkMuted}
    ${EndIf}
  ${EndIf}
  !insertmacro Button $BtnSecond 40 336 380 "$(ui_close)" OnNext
  !insertmacro FocusOn $BtnSecond
  !undef un
  nsDialogs::Show
FunctionEnd
