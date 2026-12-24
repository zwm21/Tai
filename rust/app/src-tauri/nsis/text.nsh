; Every text of the pages in pages.nsh, used as $(ui_name). Widths at 96 DPI: title and text 420 px, tick box 382 px, half a button 184 px.
; UTF-8 without a byte order mark, like the other two files here.

!macro Say name english chinese
  LangString ui_${name} ${LANG_ENGLISH} "${english}"
  LangString ui_${name} ${LANG_SIMPCHINESE} "${chinese}"
!macroend
!define Say "!insertmacro Say"

; first installation
${Say} tagline "See where your screen time goes" "看看你的时间都花在了哪里"
${Say} folder "Folder" "安装位置"
${Say} change "Change" "更改"
${Say} pickFolder "Choose where to install ${PRODUCTNAME}" "选择 ${PRODUCTNAME} 的安装位置"
${Say} desktopBox "Create a desktop shortcut" "创建桌面快捷方式"
${Say} install "Install" "安装"
${Say} recordsHere "Your earlier records are in this folder" "你之前的记录在这个文件夹里"
${Say} folderHas "${PRODUCTNAME} $ExistingVersion in this folder will be replaced by ${VERSION}" "这个文件夹里的 ${PRODUCTNAME} $ExistingVersion 会换成 ${VERSION}"
${Say} notWritable "Cannot write to this folder. Choose another one" "这个文件夹不能写入，请换一个"

; another version is installed
${Say} updateTitle "Update ${PRODUCTNAME}" "更新 ${PRODUCTNAME}"
${Say} update "Update" "更新"
${Say} kept "Your records and settings are kept" "你的记录和设置都会保留"
${Say} keptClosed "Your records and settings are kept. ${PRODUCTNAME} will be closed first" "你的记录和设置都会保留，${PRODUCTNAME} 会先关闭"
${Say} sameTitle "${PRODUCTNAME} ${VERSION} is already installed" "${PRODUCTNAME} ${VERSION} 已经装好了"
${Say} reinstall "Reinstall" "重新安装"
${Say} newerTitle "A newer version is installed" "已经装了更新的版本"
${Say} older "Install the older one anyway" "仍然安装旧版"
${Say} cancel "Cancel" "取消"

; progress
${Say} installing "Installing" "正在安装"
${Say} updating "Updating" "正在更新"
${Say} removing "Uninstalling" "正在卸载"
${Say} closing "Closing ${PRODUCTNAME}" "正在关闭 ${PRODUCTNAME}"
${Say} copying "Copying files" "正在复制文件"
${Say} deleting "Removing files" "正在删除文件"

; the end
${Say} doneTitle "${PRODUCTNAME} is ready" "${PRODUCTNAME} 装好了"
${Say} updatedTitle "Updated to ${VERSION}" "已更新到 ${VERSION}"
${Say} olderTitle "${PRODUCTNAME} ${VERSION} is ready" "${PRODUCTNAME} ${VERSION} 装好了"
${Say} doneText "It lives in the system tray" "它会待在系统托盘里"
${Say} againText "It is running in the system tray again" "它已经重新在系统托盘里运行"
${Say} open "Open ${PRODUCTNAME}" "打开 ${PRODUCTNAME}"
${Say} close "Close" "关闭"

; failures
${Say} failTitle "Not installed" "没有装上"
${Say} failRemove "Not fully uninstalled" "没有卸载完"
${Say} unchanged "The installed version was not changed." "原来的版本没有变。"
${Say} closeFirst "${PRODUCTNAME} is still running. Close it first and try again." "${PRODUCTNAME} 还在运行，请先关闭 ${PRODUCTNAME} 再试。"
${Say} exeUsed "“$OtherName” is using ${MAINBINARYNAME}.exe. Close it first and try again." "“$OtherName”正在使用 ${MAINBINARYNAME}.exe，请先关闭它再试。"
${Say} diskFull "Not enough disk space, $NeedMb MB are needed." "磁盘空间不够，需要 $NeedMb MB。"
${Say} writeFailed "The files could not be written. The disk may be full, the folder write-protected, or an antivirus program has stopped it." "文件写不进去。$\r$\n可能是磁盘满了、文件夹不能写入，或被安全软件拦下。"

; uninstaller
${Say} removeTitle "Uninstall ${PRODUCTNAME}" "卸载 ${PRODUCTNAME}"
${Say} removeText "Your records stay in the folder unless you tick the box" "不勾选时，你的记录会留在安装文件夹里"
${Say} removeBox "Also delete my records, settings and backups in this folder" "同时删除我的记录、设置和这个文件夹里的备份"
${Say} remove "Uninstall" "卸载"
${Say} goneTitle "${PRODUCTNAME} is uninstalled" "${PRODUCTNAME} 已卸载"
${Say} goneKept "Your records are still in" "你的记录还留在"
${Say} goneSome "Some records could not be deleted, they are still in" "有些记录没删掉，还留在"
${Say} goneAll "Your records were deleted too" "你的记录也已删除"
${Say} goneLinks "Some folders were links to other places.$\r$\nOnly the links were removed, the files there are kept" "有的文件夹是指向别处的链接，$\r$\n只去掉了链接，那边的文件都还在"
