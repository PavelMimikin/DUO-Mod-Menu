package main

import (
	"archive/zip"
	"context"
	"crypto/sha256"
	"debug/pe"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

const repo = "PavelMimikin/DUO-Mod-Menu"
const assetName = "DUO-Windows-x64.zip"
const maxArchive = 180 << 20
const stateRel = "mods/ViceLink/duo-launcher.json"

var client = &http.Client{Timeout: 2 * time.Minute, CheckRedirect: func(req *http.Request, via []*http.Request) error {
	if len(via) > 8 || !trustedURL(req.URL) {
		return errors.New("Недопустимый адрес перенаправления")
	}
	return nil
}}
var managed = []string{"mods/ViceLink.dll", "mods/ViceLink/rvas.json", "mods/ViceLink/cloudflared.exe"}

type installState struct {
	Version   string `json:"version"`
	SHA256    string `json:"sha256"`
	Installed string `json:"installed"`
}
type releaseAsset struct {
	Name   string `json:"name"`
	URL    string `json:"browser_download_url"`
	Digest string `json:"digest"`
	Size   int64  `json:"size"`
}
type release struct {
	Tag        string         `json:"tag_name"`
	Draft      bool           `json:"draft"`
	Prerelease bool           `json:"prerelease"`
	Assets     []releaseAsset `json:"assets"`
}

func trustedURL(u *url.URL) bool {
	h := strings.ToLower(u.Hostname())
	return u.Scheme == "https" && u.User == nil && (u.Port() == "" || u.Port() == "443") && (h == "github.com" || h == "api.github.com" || h == "release-assets.githubusercontent.com" || h == "objects.githubusercontent.com" || h == "github-releases.githubusercontent.com")
}
func get(ctx context.Context, address string) (*http.Response, error) {
	u, e := url.Parse(address)
	if e != nil || !trustedURL(u) {
		return nil, errors.New("Небезопасный адрес загрузки")
	}
	r, e := http.NewRequestWithContext(ctx, "GET", address, nil)
	if e != nil {
		return nil, e
	}
	r.Header.Set("User-Agent", "DUO-Launcher/1.2")
	if u.Hostname() == "api.github.com" {
		r.Header.Set("Accept", "application/vnd.github+json")
	}
	return client.Do(r)
}
func version(s string) ([3]int, bool) {
	var v [3]int
	parts := strings.Split(strings.TrimPrefix(s, "v"), ".")
	if len(parts) != 3 {
		return v, false
	}
	for i, p := range parts {
		if p == "" || len(p) > 8 {
			return v, false
		}
		for _, c := range p {
			if c < '0' || c > '9' {
				return v, false
			}
		}
		n, e := strconv.Atoi(p)
		if e != nil {
			return v, false
		}
		v[i] = n
	}
	return v, true
}
func newer(a, b string) bool {
	x, ok := version(a)
	if !ok {
		return false
	}
	y, ok := version(b)
	if !ok {
		return true
	}
	for i := range x {
		if x[i] != y[i] {
			return x[i] > y[i]
		}
	}
	return false
}
func latest(ctx context.Context) (release, releaseAsset, error) {
	var r release
	var a releaseAsset
	resp, e := get(ctx, "https://api.github.com/repos/"+repo+"/releases/latest")
	if e != nil {
		return r, a, e
	}
	defer resp.Body.Close()
	if resp.StatusCode == 404 {
		return r, a, errors.New("Публичный релиз DUO ещё не опубликован. Можно установить локальный ZIP.")
	}
	if resp.StatusCode != 200 {
		return r, a, fmt.Errorf("GitHub: HTTP %d", resp.StatusCode)
	}
	if e = json.NewDecoder(io.LimitReader(resp.Body, 4<<20)).Decode(&r); e != nil {
		return r, a, e
	}
	if _, ok := version(r.Tag); !ok || r.Draft || r.Prerelease {
		return r, a, errors.New("Нет подходящей стабильной версии")
	}
	for _, v := range r.Assets {
		if v.Name == assetName {
			a = v
			break
		}
	}
	if a.Name == "" {
		return r, a, errors.New("В релизе отсутствует " + assetName)
	}
	prefix := "https://github.com/" + repo + "/releases/download/" + r.Tag + "/"
	if a.URL != prefix+assetName || a.Size <= 0 || a.Size > maxArchive {
		return r, a, errors.New("Некорректный адрес или размер пакета")
	}
	if _, e := digest(a.Digest); e != nil {
		return r, a, e
	}
	return r, a, nil
}
func digest(s string) (string, error) {
	if !strings.HasPrefix(s, "sha256:") {
		return "", errors.New("GitHub не предоставил SHA-256 пакета. Установка отменена.")
	}
	s = strings.ToLower(strings.TrimPrefix(s, "sha256:"))
	b, e := hex.DecodeString(s)
	if e != nil || len(b) != 32 {
		return "", errors.New("Некорректная SHA-256")
	}
	return s, nil
}
func download(ctx context.Context, a releaseAsset) (string, string, error) {
	want, e := digest(a.Digest)
	if e != nil {
		return "", "", e
	}
	r, e := get(ctx, a.URL)
	if e != nil {
		return "", "", e
	}
	defer r.Body.Close()
	if r.StatusCode != 200 {
		return "", "", fmt.Errorf("Загрузка: HTTP %d", r.StatusCode)
	}
	f, e := os.CreateTemp("", "duo-release-*.zip")
	if e != nil {
		return "", "", e
	}
	name := f.Name()
	h := sha256.New()
	n, e := io.Copy(io.MultiWriter(f, h), io.LimitReader(r.Body, maxArchive+1))
	ce := f.Close()
	if e == nil {
		e = ce
	}
	got := hex.EncodeToString(h.Sum(nil))
	if e != nil || n != a.Size || got != want {
		os.Remove(name)
		if e == nil {
			e = errors.New("Размер или SHA-256 скачанного пакета не совпадает")
		}
		return "", "", e
	}
	return name, got, nil
}
func fileSHA(path string) (string, error) {
	f, e := os.Open(path)
	if e != nil {
		return "", e
	}
	defer f.Close()
	h := sha256.New()
	n, e := io.Copy(h, io.LimitReader(f, maxArchive+1))
	if e != nil {
		return "", e
	}
	if n > maxArchive {
		return "", errors.New("Слишком большой ZIP")
	}
	return hex.EncodeToString(h.Sum(nil)), nil
}
func exists(path string) bool { _, e := os.Lstat(path); return e == nil }
func regular(path string) bool {
	i, e := os.Lstat(path)
	return e == nil && i.Mode().IsRegular() && !isReparse(path)
}
func checkRoot(root string) error {
	if root == "" || !filepath.IsAbs(root) {
		return errors.New("Выберите папку VODKA")
	}
	for p := filepath.Clean(root); ; p = filepath.Dir(p) {
		i, e := os.Lstat(p)
		if e != nil {
			return e
		}
		if !i.IsDir() || i.Mode()&os.ModeSymlink != 0 || isReparse(p) {
			return fmt.Errorf("Выберите обычный каталог без ссылок: %s", p)
		}
		if filepath.Dir(p) == p {
			break
		}
	}
	if !regular(filepath.Join(root, "vodka.exe")) {
		return errors.New("В выбранной папке нет vodka.exe")
	}
	for _, p := range []string{"mods", "mods/ViceLink", ".duo-backups", "mods/ViceLink.dll", "mods/ViceLink/rvas.json", "mods/ViceLink/cloudflared.exe", stateRel} {
		p = filepath.Join(root, filepath.FromSlash(p))
		if i, e := os.Lstat(p); e == nil {
			if i.Mode()&os.ModeSymlink != 0 || isReparse(p) {
				return fmt.Errorf("Ссылка или точка перенаправления: %s", p)
			}
			if strings.HasSuffix(p, ".dll") || strings.HasSuffix(p, ".json") || strings.HasSuffix(p, ".exe") {
				if !i.Mode().IsRegular() {
					return fmt.Errorf("Необычный тип файла: %s", p)
				}
			} else if !i.IsDir() {
				return fmt.Errorf("Не каталог: %s", p)
			}
		} else if !os.IsNotExist(e) {
			return e
		}
	}
	for _, p := range []string{"mods/GotTwoApplesMP.dll", "bin/mods/ViceLink.dll", "mods/mods/ViceLink.dll", "mods/ViceLink/ViceLink.dll", "ViceLink.dll"} {
		if exists(filepath.Join(root, filepath.FromSlash(p))) {
			return fmt.Errorf("Обнаружена другая копия мода: %s. Переместите её вручную перед установкой.", p)
		}
	}
	return nil
}
func status(root string) string {
	if e := checkRoot(root); e != nil {
		return e.Error()
	}
	if !regular(filepath.Join(root, "mods", "ViceLink.dll")) {
		return "Мод не установлен"
	}
	s := readState(root)
	if s.Version == "" {
		return "Мод установлен вручную · версия неизвестна"
	}
	if s.Version == "local" {
		return "Установлено из ZIP · версия неизвестна"
	}
	return "Установлено: " + s.Version
}
func readState(root string) installState {
	var s installState
	p := filepath.Join(root, filepath.FromSlash(stateRel))
	if !regular(p) {
		return s
	}
	f, e := os.Open(p)
	if e == nil {
		defer f.Close()
		_ = json.NewDecoder(io.LimitReader(f, 65536)).Decode(&s)
	}
	return s
}
func safeExtract(zipPath, stage string) ([]string, error) {
	r, e := zip.OpenReader(zipPath)
	if e != nil {
		return nil, e
	}
	defer r.Close()
	if len(r.File) > 2000 {
		return nil, errors.New("Слишком много файлов в архиве")
	}
	// Validate every name before selecting a single coherent package layout.
	entries := map[string][]*zip.File{}
	sourceArchive := false
	for _, z := range r.File {
		n := strings.ReplaceAll(z.Name, "\\", "/")
		for _, part := range strings.Split(n, "/") {
			if part == ".." || part == "." || strings.Contains(part, ":") || strings.ContainsRune(part, 0) {
				return nil, errors.New("Небезопасный путь в ZIP")
			}
		}
		if strings.HasPrefix(n, "/") || z.Mode()&os.ModeSymlink != 0 {
			return nil, errors.New("Небезопасная запись в ZIP")
		}
		n = strings.ToLower(n)
		if n == "cargo.toml" || strings.HasSuffix(n, "/cargo.toml") || n == "core.go" || strings.HasSuffix(n, "/core.go") {
			sourceArchive = true
		}
		entries[n] = append(entries[n], z)
	}
	var roots []string
	for n := range entries {
		if n != "vicelink.dll" && !strings.HasSuffix(n, "/vicelink.dll") {
			continue
		}
		prefix := strings.TrimSuffix(n, "vicelink.dll")
		if len(entries[prefix+"vicelink/rvas.json"]) != 0 {
			roots = append(roots, prefix)
		}
	}
	if len(roots) == 0 {
		if sourceArchive {
			return nil, errors.New("Выбран архив исходников, а не готовый мод. В нём нет комплекта ViceLink.dll и ViceLink/rvas.json. Выберите DUO-Windows-x64.zip из релиза или готовый DUO-2.3-RU-VODKA.zip (старая версия).")
		}
		return nil, errors.New("Неполный установочный ZIP: нужны ViceLink.dll и ViceLink/rvas.json в одной папке (обычно mods). Выберите готовый архив мода, не исходники.")
	}
	if len(roots) != 1 {
		return nil, errors.New("В ZIP несколько комплектов мода. Выберите архив с одной версией DUO.")
	}
	seen := map[string]bool{}
	var selected []string
	var total uint64
	for _, p := range managed {
		items := entries[roots[0]+strings.ToLower(strings.TrimPrefix(p, "mods/"))]
		if len(items) == 0 {
			continue
		}
		if len(items) != 1 {
			return nil, errors.New("Дубликат файла в ZIP: " + p)
		}
		z := items[0]
		if seen[p] || !z.Mode().IsRegular() {
			return nil, errors.New("Дубликат или неверный тип файла в ZIP: " + p)
		}
		seen[p] = true
		total += z.UncompressedSize64
		if z.UncompressedSize64 == 0 || z.UncompressedSize64 > 100<<20 || total > 160<<20 {
			return nil, errors.New("Неверный размер файлов пакета")
		}
		dest := filepath.Join(stage, filepath.FromSlash(p))
		if e = os.MkdirAll(filepath.Dir(dest), 0700); e != nil {
			return nil, e
		}
		src, e := z.Open()
		if e != nil {
			return nil, e
		}
		out, e := os.OpenFile(dest, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
		if e != nil {
			src.Close()
			return nil, e
		}
		copied, e := io.Copy(out, io.LimitReader(src, int64(z.UncompressedSize64)+1))
		ce := out.Close()
		src.Close()
		if e == nil {
			e = ce
		}
		if e != nil || copied != int64(z.UncompressedSize64) {
			return nil, errors.New("Ошибка распаковки: " + p)
		}
		selected = append(selected, p)
	}
	if !seen[managed[0]] || !seen[managed[1]] {
		return nil, errors.New("В ZIP должны быть mods/ViceLink.dll и mods/ViceLink/rvas.json")
	}
	for _, p := range selected {
		f := filepath.Join(stage, filepath.FromSlash(p))
		if strings.HasSuffix(p, ".json") {
			b, e := os.ReadFile(f)
			if e != nil || !json.Valid(b) {
				return nil, errors.New("Некорректный rvas.json")
			}
		} else {
			pef, e := pe.Open(f)
			if e != nil {
				return nil, errors.New("Некорректный PE-файл: " + p)
			}
			is64 := pef.Machine == pe.IMAGE_FILE_MACHINE_AMD64
			isDLL := pef.Characteristics&pe.IMAGE_FILE_DLL != 0
			pef.Close()
			if !is64 || isDLL != strings.HasSuffix(p, ".dll") {
				return nil, errors.New("Ожидается Windows x64: " + p)
			}
		}
	}
	return selected, nil
}
func install(root, zipPath, ver, sha string, checkRunning func() error) (string, error) {
	return installWithRename(root, zipPath, ver, sha, checkRunning, os.Rename)
}
func installWithRename(root, zipPath, ver, sha string, checkRunning func() error, rename func(string, string) error) (string, error) {
	if e := checkRoot(root); e != nil {
		return "", e
	}
	if e := checkRunning(); e != nil {
		return "", e
	}
	lock := filepath.Join(root, ".duo-install.lock")
	lf, e := os.OpenFile(lock, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if e != nil {
		return "", errors.New("Установка уже выполняется или остался .duo-install.lock. Проверьте, что другие установщики закрыты.")
	}
	lf.Close()
	defer os.Remove(lock)
	stage, e := os.MkdirTemp(root, ".duo-stage-")
	if e != nil {
		return "", e
	}
	defer os.RemoveAll(stage) // keep verified copy in staging: local ZIP may change during copy
	f, e := os.Open(zipPath)
	if e != nil {
		return "", e
	}
	copyPath := filepath.Join(stage, "package.zip")
	dst, e := os.Create(copyPath)
	if e != nil {
		f.Close()
		return "", e
	}
	h := sha256.New()
	n, e := io.Copy(io.MultiWriter(dst, h), io.LimitReader(f, maxArchive+1))
	f.Close()
	ce := dst.Close()
	if e == nil {
		e = ce
	}
	if e != nil || n > maxArchive {
		return "", errors.New("Не удалось скопировать ZIP или превышен лимит размера")
	}
	got := hex.EncodeToString(h.Sum(nil))
	if sha != "" && sha != got {
		return "", errors.New("ZIP изменился после проверки SHA-256")
	}
	files, e := safeExtract(copyPath, stage)
	if e != nil {
		return "", e
	}
	b, _ := json.MarshalIndent(installState{ver, got, time.Now().UTC().Format(time.RFC3339)}, "", "  ")
	if e = os.WriteFile(filepath.Join(stage, filepath.FromSlash(stateRel)), b, 0600); e != nil {
		return "", e
	}
	files = append(files, stateRel)
	if e = checkRoot(root); e != nil {
		return "", e
	}
	if e = checkRunning(); e != nil {
		return "", e
	}
	backupRoot := filepath.Join(root, ".duo-backups")
	if e = os.MkdirAll(backupRoot, 0700); e != nil {
		return "", e
	}
	backup, e := os.MkdirTemp(backupRoot, time.Now().Format("2006-01-02_15-04-05-"))
	if e != nil {
		return "", e
	}
	type change struct {
		p         string
		old       bool
		installed bool
	}
	var changes []change
	rollback := func(cause error) (string, error) {
		var fails []string
		for i := len(changes) - 1; i >= 0; i-- {
			c := changes[i]
			target := filepath.Join(root, filepath.FromSlash(c.p))
			if c.installed {
				if e := os.Remove(target); e != nil {
					fails = append(fails, e.Error())
					continue
				}
			}
			if c.old {
				if e := rename(filepath.Join(backup, filepath.FromSlash(c.p)), target); e != nil {
					fails = append(fails, e.Error())
				}
			}
		}
		if len(fails) > 0 {
			return backup, fmt.Errorf("%v. Откат не завершён: %s. Копии: %s", cause, strings.Join(fails, "; "), backup)
		}
		return backup, fmt.Errorf("%v. Изменения отменены.", cause)
	}
	for _, p := range files {
		target := filepath.Join(root, filepath.FromSlash(p))
		old := filepath.Join(backup, filepath.FromSlash(p))
		if e = os.MkdirAll(filepath.Dir(target), 0700); e != nil {
			return rollback(e)
		}
		c := change{p: p}
		if exists(target) {
			if !regular(target) {
				return rollback(errors.New("Небезопасный файл: " + p))
			}
			if e = os.MkdirAll(filepath.Dir(old), 0700); e != nil {
				return rollback(e)
			}
			if e = rename(target, old); e != nil {
				return rollback(e)
			}
			c.old = true
		}
		changes = append(changes, c)
		if e = rename(filepath.Join(stage, filepath.FromSlash(p)), target); e != nil {
			return rollback(e)
		}
		changes[len(changes)-1].installed = true
	}
	return backup, nil
}
