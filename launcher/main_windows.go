//go:build windows

package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"syscall"
	"time"
	"unsafe"
)

var user = syscall.NewLazyDLL("user32.dll")
var kernel = syscall.NewLazyDLL("kernel32.dll")
var shell = syscall.NewLazyDLL("shell32.dll")
var ole = syscall.NewLazyDLL("ole32.dll")
var dialog = syscall.NewLazyDLL("comdlg32.dll")
var gdi = syscall.NewLazyDLL("gdi32.dll")
var create = user.NewProc("CreateWindowExW")
var def = user.NewProc("DefWindowProcW")
var send = user.NewProc("SendMessageW")
var post = user.NewProc("PostMessageW")
var settext = user.NewProc("SetWindowTextW")
var enable = user.NewProc("EnableWindow")
var hwnd, pathBox, installLabel, updateLabel, infoLabel, checkBtn, onlineBtn, localBtn, browseBtn, backupBtn, launchBtn uintptr
var controls []uintptr
var root string
var current release
var asset releaseAsset
var busy bool
var font, titleFont uintptr
var results = make(chan result, 1)

type result struct {
	kind, msg string
	rel       release
	asset     releaseAsset
	err       error
}

const (
	wmCommand = 0x111
	wmDestroy = 2
	wmClose   = 0x10
	wmDone    = 0x8001
	wmFont    = 0x30
	idBrowse  = 101
	idCheck   = 102
	idOnline  = 103
	idLocal   = 104
	idBackup  = 105
	idLaunch  = 106
)

func u(s string) *uint16        { p, _ := syscall.UTF16PtrFromString(s); return p }
func label(h uintptr, s string) { settext.Call(h, uintptr(unsafe.Pointer(u(s)))) }
func message(s string, flags uintptr) uintptr {
	r, _, _ := user.NewProc("MessageBoxW").Call(hwnd, uintptr(unsafe.Pointer(u(s))), uintptr(unsafe.Pointer(u("DUO Launcher"))), flags)
	return r
}
func setEnabled(h uintptr, b bool) {
	var x uintptr
	if b {
		x = 1
	}
	enable.Call(h, x)
}
func refresh() {
	label(pathBox, root)
	label(installLabel, status(root))
	ok := !busy && checkRoot(root) == nil
	setEnabled(browseBtn, !busy)
	setEnabled(checkBtn, !busy)
	setEnabled(localBtn, ok)
	setEnabled(backupBtn, ok && exists(filepath.Join(root, ".duo-backups")))
	setEnabled(launchBtn, ok)
	online := ok && asset.Name != ""
	if online {
		v := readState(root).Version
		if regular(filepath.Join(root, "mods", "ViceLink.dll")) {
			if _, valid := version(v); valid && !newer(current.Tag, v) {
				online = false
			}
		}
	}
	setEnabled(onlineBtn, online)
	if asset.Name != "" {
		if ok && regular(filepath.Join(root, "mods", "ViceLink.dll")) && !online {
			label(updateLabel, "GitHub: "+current.Tag+" · установлена актуальная или более новая версия")
		} else {
			label(updateLabel, "GitHub: "+current.Tag+" · доступен пакет")
		}
	}
}
func confpath() string {
	d, e := os.UserConfigDir()
	if e != nil {
		return ""
	}
	return filepath.Join(d, "DUO Launcher", "settings.json")
}
func load() {
	p := confpath()
	if p == "" {
		return
	}
	b, e := os.ReadFile(p)
	if e == nil {
		var c struct{ Path string }
		if json.Unmarshal(b, &c) == nil && checkRoot(c.Path) == nil {
			root = c.Path
		}
	}
}
func save() {
	p := confpath()
	if p == "" {
		return
	}
	if os.MkdirAll(filepath.Dir(p), 0700) == nil {
		b, _ := json.Marshal(struct{ Path string }{root})
		_ = os.WriteFile(p, b, 0600)
	}
}
func isReparse(p string) bool {
	v, e := syscall.GetFileAttributes(u(p))
	return e == nil && v&0x400 != 0
}

type processEntry struct {
	Size, Usage, PID        uint32
	Heap                    uintptr
	Module, Threads, Parent uint32
	Pri                     int32
	Flags                   uint32
	Exe                     [260]uint16
}

func gameClosed() error {
	snap, _, e := kernel.NewProc("CreateToolhelp32Snapshot").Call(2, 0)
	if snap == ^uintptr(0) {
		return fmt.Errorf("Не удалось проверить запущенные процессы: %v", e)
	}
	defer kernel.NewProc("CloseHandle").Call(snap)
	var pe processEntry
	pe.Size = uint32(unsafe.Sizeof(pe))
	r, _, e := kernel.NewProc("Process32FirstW").Call(snap, uintptr(unsafe.Pointer(&pe)))
	if r == 0 {
		return fmt.Errorf("Не удалось проверить запущенные процессы: %v", e)
	}
	for r != 0 {
		n := strings.ToLower(syscall.UTF16ToString(pe.Exe[:]))
		if n == "vodka.exe" || n == "larp.exe" || strings.HasPrefix(n, "game_scarlett") || n == "vodka-launcher.exe" || n == "vodka_launcher.exe" {
			return errors.New("Закройте игру и VODKA перед установкой или обновлением.")
		}
		r, _, _ = kernel.NewProc("Process32NextW").Call(snap, uintptr(unsafe.Pointer(&pe)))
	}
	return nil
}

type browseInfo struct {
	Owner, Root, Display, Title uintptr
	Flags                       uint32
	Callback, Param             uintptr
	Image                       int32
}

func chooseFolder() string {
	var display [260]uint16
	title := u("Выберите папку, в которой находится vodka.exe")
	bi := browseInfo{Owner: hwnd, Display: uintptr(unsafe.Pointer(&display[0])), Title: uintptr(unsafe.Pointer(title)), Flags: 0x41}
	pid, _, _ := shell.NewProc("SHBrowseForFolderW").Call(uintptr(unsafe.Pointer(&bi)))
	runtime.KeepAlive(title)
	runtime.KeepAlive(display)
	if pid == 0 {
		return ""
	}
	defer ole.NewProc("CoTaskMemFree").Call(pid)
	var p [260]uint16
	r, _, _ := shell.NewProc("SHGetPathFromIDListW").Call(pid, uintptr(unsafe.Pointer(&p[0])))
	if r == 0 {
		return ""
	}
	return syscall.UTF16ToString(p[:])
}

type openName struct {
	Size                                         uint32
	Owner, Instance, Filter, CustomFilter        uintptr
	MaxCustom, FilterIndex                       uint32
	File                                         uintptr
	MaxFile                                      uint32
	FileTitle                                    uintptr
	MaxFileTitle                                 uint32
	InitialDir, Title                            uintptr
	Flags                                        uint32
	FileOffset, FileExtension                    uint16
	DefExt, CustomData, Hook, Template, Reserved uintptr
	Reserved2, FlagsEx                           uint32
}

func chooseZip() string {
	var b [32768]uint16
	title, ext := u("Выберите архив DUO"), u("zip")
	f := []uint16{'Z', 'I', 'P', ' ', '(', '*', '.', 'z', 'i', 'p', ')', 0, '*', '.', 'z', 'i', 'p', 0, 0}
	o := openName{Owner: hwnd, Filter: uintptr(unsafe.Pointer(&f[0])), FilterIndex: 1, File: uintptr(unsafe.Pointer(&b[0])), MaxFile: uint32(len(b)), Title: uintptr(unsafe.Pointer(title)), Flags: 0x800 | 0x1000 | 0x80000 | 0x8, DefExt: uintptr(unsafe.Pointer(ext))}
	o.Size = uint32(unsafe.Sizeof(o))
	r, _, _ := dialog.NewProc("GetOpenFileNameW").Call(uintptr(unsafe.Pointer(&o)))
	runtime.KeepAlive(f)
	runtime.KeepAlive(b)
	runtime.KeepAlive(title)
	runtime.KeepAlive(ext)
	if r == 0 {
		return ""
	}
	return syscall.UTF16ToString(b[:])
}
func work(kind, msg string, fn func() result) {
	if busy {
		return
	}
	busy = true
	label(infoLabel, msg)
	refresh()
	go func() { r := fn(); r.kind = kind; results <- r; post.Call(hwnd, wmDone, 0, 0) }()
}
func check() {
	asset = releaseAsset{}
	current = release{}
	label(updateLabel, "GitHub: проверка…")
	work("check", "Проверка обновлений…", func() result {
		ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
		defer cancel()
		r, a, e := latest(ctx)
		return result{rel: r, asset: a, err: e}
	})
}
func runOnline() {
	if asset.Name == "" || busy {
		return
	}
	v, a, p := current.Tag, asset, root
	if message("Установить DUO "+v+"?\nЗакройте VODKA и игру. Настройки сохранятся.", 0x24) != 6 {
		return
	}
	work("install", "Загрузка и проверка SHA-256…", func() result {
		if e := gameClosed(); e != nil {
			return result{err: e}
		}
		z, hash, e := download(context.Background(), a)
		if e != nil {
			return result{err: e}
		}
		defer os.Remove(z)
		b, e := install(p, z, v, hash, gameClosed)
		return result{msg: b, err: e}
	})
}
func runLocal() {
	z := chooseZip()
	if z == "" {
		return
	}
	if message("Локальный ZIP не проверяется по GitHub. Используйте только доверенный архив.\nСтарая сборка DUO 2.3 может вылетать. Продолжить?", 0x34) != 6 {
		return
	}
	p := root
	work("install", "Проверка и установка локального архива…", func() result { b, e := install(p, z, "local", "", gameClosed); return result{msg: b, err: e} })
}
func done() {
	r := <-results
	busy = false
	if r.kind == "check" {
		if r.err != nil {
			label(updateLabel, "GitHub: обновление недоступно")
			label(infoLabel, r.err.Error())
		} else {
			current = r.rel
			asset = r.asset
			label(updateLabel, "GitHub: "+current.Tag)
			if root != "" && regular(filepath.Join(root, "mods", "ViceLink.dll")) && !newer(current.Tag, readState(root).Version) {
				label(infoLabel, "Установлена актуальная или более новая версия.")
			} else {
				label(infoLabel, "Релиз найден. Выберите папку VODKA и нажмите «Установить / обновить».")
			}
		}
	} else if r.err != nil {
		label(infoLabel, "Ошибка установки. Подробности в сообщении.")
		message(r.err.Error(), 0x10)
	} else {
		label(infoLabel, "Готово. Запустите VODKA. Меню открывается клавишей F11.")
		message("Мод установлен.\nРезервная копия: "+r.msg, 0x40)
	}
	refresh()
}
func wndProc(h uintptr, m uint32, w, l uintptr) uintptr {
	switch m {
	case wmCommand:
		if busy {
			return 0
		}
		switch w & 0xffff {
		case idBrowse:
			p := chooseFolder()
			if p != "" {
				if e := checkRoot(p); e != nil {
					message(e.Error(), 0x30)
				} else {
					root = p
					save()
					refresh()
				}
			}
		case idCheck:
			check()
		case idOnline:
			runOnline()
		case idLocal:
			runLocal()
		case idLaunch:
			if checkRoot(root) == nil {
				if e := gameClosed(); e != nil {
					message(e.Error(), 0x30)
				} else {
					cmd := exec.Command(filepath.Join(root, "vodka.exe"))
					cmd.Dir = root
					if e := cmd.Start(); e != nil {
						message(e.Error(), 0x10)
					} else {
						_ = cmd.Process.Release()
					}
				}
			}
		case idBackup:
			if checkRoot(root) == nil {
				_ = exec.Command("explorer.exe", filepath.Join(root, ".duo-backups")).Start()
			}
		}
		return 0
	case wmDone:
		done()
		return 0
	case wmClose:
		if busy {
			message("Дождитесь окончания операции, чтобы не повредить файлы.", 0x30)
			return 0
		}
	case wmDestroy:
		user.NewProc("PostQuitMessage").Call(0)
		return 0
	}
	r, _, _ := def.Call(h, uintptr(m), w, l)
	return r
}

type wndClass struct {
	Size, Style                                                uint32
	Proc                                                       uintptr
	ClsExtra, WndExtra                                         int32
	Instance, Icon, Cursor, Background, Menu, Class, SmallIcon uintptr
}
type winMsg struct {
	Hwnd           uintptr
	Message        uint32
	WParam, LParam uintptr
	Time           uint32
	X, Y           int32
	Private        uint32
}

func makeFont(height, weight int32) uintptr {
	r, _, _ := gdi.NewProc("CreateFontW").Call(uintptr(int64(height)), 0, 0, 0, uintptr(weight), 0, 0, 0, 1, 0, 0, 5, 0, uintptr(unsafe.Pointer(u("Segoe UI"))))
	return r
}
func child(cls, s string, x, y, w, h int, id int, style uintptr, ex uintptr) uintptr {
	r, _, _ := create.Call(ex, uintptr(unsafe.Pointer(u(cls))), uintptr(unsafe.Pointer(u(s))), 0x50000000|style, uintptr(x), uintptr(y), uintptr(w), uintptr(h), hwnd, uintptr(id), 0, 0)
	send.Call(r, wmFont, font, 1)
	controls = append(controls, r)
	return r
}
func main() {
	runtime.LockOSThread()
	ole.NewProc("OleInitialize").Call(0)
	defer ole.NewProc("OleUninitialize").Call()
	inst, _, _ := kernel.NewProc("GetModuleHandleW").Call(0)
	cursor, _, _ := user.NewProc("LoadCursorW").Call(0, 32512)
	ic, _, _ := user.NewProc("LoadIconW").Call(0, 32512)
	cls := u("DUO_Launcher_Window")
	wc := wndClass{Size: uint32(unsafe.Sizeof(wndClass{})), Proc: syscall.NewCallback(wndProc), Instance: inst, Cursor: cursor, Icon: ic, SmallIcon: ic, Background: 16, Class: uintptr(unsafe.Pointer(cls))}
	r, _, _ := user.NewProc("RegisterClassExW").Call(uintptr(unsafe.Pointer(&wc)))
	runtime.KeepAlive(cls)
	if r == 0 {
		return
	}
	hwnd, _, _ = create.Call(0, uintptr(unsafe.Pointer(cls)), uintptr(unsafe.Pointer(u("DUO Launcher 1.2 — VODKA"))), 0x00CA0000, 0x80000000, 0x80000000, 650, 440, 0, 0, inst, 0)
	if hwnd == 0 {
		return
	}
	font = makeFont(-16, 400)
	titleFont = makeFont(-30, 700)
	defer gdi.NewProc("DeleteObject").Call(font)
	defer gdi.NewProc("DeleteObject").Call(titleFont)
	h := child("STATIC", "DUO Launcher 1.2", 24, 16, 590, 40, 0, 0, 0)
	send.Call(h, wmFont, titleFont, 1)
	child("STATIC", "Установка и обновление мода для VODKA", 25, 61, 590, 25, 0, 0, 0)
	child("STATIC", "Папка VODKA", 25, 100, 590, 24, 0, 0, 0)
	pathBox = child("EDIT", "", 25, 125, 455, 30, 0, 0x800|0x80|0x10000, 0x200)
	browseBtn = child("BUTTON", "Обзор…", 490, 124, 125, 32, idBrowse, 0x10000, 0)
	installLabel = child("STATIC", "", 25, 165, 590, 26, 0, 0, 0)
	updateLabel = child("STATIC", "GitHub: —", 25, 192, 590, 26, 0, 0, 0)
	checkBtn = child("BUTTON", "Проверить", 25, 232, 140, 38, idCheck, 0x10000, 0)
	onlineBtn = child("BUTTON", "Установить / обновить", 174, 232, 234, 38, idOnline, 0x10000, 0)
	localBtn = child("BUTTON", "Установить ZIP…", 417, 232, 198, 38, idLocal, 0x10000, 0)
	backupBtn = child("BUTTON", "Резервные копии", 25, 280, 185, 31, idBackup, 0x10000, 0)
	launchBtn = child("BUTTON", "Запустить VODKA", 417, 280, 198, 31, idLaunch, 0x10000, 0)
	infoLabel = child("STATIC", "Выберите папку VODKA.", 25, 323, 590, 56, 0, 0, 0)
	load()
	refresh()
	user.NewProc("ShowWindow").Call(hwnd, 5)
	user.NewProc("UpdateWindow").Call(hwnd)
	check()
	var msg winMsg
	for {
		r, _, _ := user.NewProc("GetMessageW").Call(uintptr(unsafe.Pointer(&msg)), 0, 0, 0)
		if int32(r) <= 0 {
			break
		}
		if d, _, _ := user.NewProc("IsDialogMessageW").Call(hwnd, uintptr(unsafe.Pointer(&msg))); d == 0 {
			user.NewProc("TranslateMessage").Call(uintptr(unsafe.Pointer(&msg)))
			user.NewProc("DispatchMessageW").Call(uintptr(unsafe.Pointer(&msg)))
		}
	}
}
