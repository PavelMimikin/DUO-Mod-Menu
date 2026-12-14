package main

import (
	"archive/zip"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestVersion(t *testing.T) {
	for _, c := range []struct {
		a, b string
		want bool
	}{{"v2.10.0", "v2.9.9", true}, {"v2.3.0", "2.3.0", false}, {"v1.0.0", "v2.0.0", false}, {"v2.3.0-beta", "v2.2.0", false}, {"v3.0.0", "local", true}} {
		if newer(c.a, c.b) != c.want {
			t.Fatalf("version %v", c)
		}
	}
}
func TestTrust(t *testing.T) {
	for _, s := range []string{"https://github.com.evil.example/a", "http://github.com/a", "https://evil.example/a", "https://github.com:123/a", "https://name@github.com/a"} {
		u, _ := url.Parse(s)
		if trustedURL(u) {
			t.Fatal(s)
		}
	}
	u, _ := url.Parse("https://release-assets.githubusercontent.com/a")
	if !trustedURL(u) {
		t.Fatal("valid host rejected")
	}
	if _, e := digest("sha256:" + strings.Repeat("a", 64)); e != nil {
		t.Fatal(e)
	}
	if _, e := digest(""); e == nil {
		t.Fatal("missing hash accepted")
	}
}
func TestUnsafeZIP(t *testing.T) {
	for _, name := range []string{"../escape", "mods/../outside", "C:/escape", "/absolute", "mods/ViceLink.dll"} {
		d := t.TempDir()
		p := filepath.Join(d, "x.zip")
		f, e := os.Create(p)
		if e != nil {
			t.Fatal(e)
		}
		w := zip.NewWriter(f)
		ent, e := w.Create(name)
		if e != nil {
			t.Fatal(e)
		}
		ent.Write([]byte("fake"))
		w.Close()
		f.Close()
		if _, e = safeExtract(p, filepath.Join(d, "stage")); e == nil {
			t.Fatalf("bad ZIP accepted: %s", name)
		}
	}
}
func TestActualPackage(t *testing.T) {
	archive := os.Getenv("DUO_TEST_ARCHIVE")
	if archive == "" {
		t.Skip("Set DUO_TEST_ARCHIVE to test a real package")
	}
	root := t.TempDir()
	if e := os.WriteFile(filepath.Join(root, "vodka.exe"), []byte("fixture, not executable"), 0600); e != nil {
		t.Fatal(e)
	}
	ok := func() error { return nil }
	if _, e := install(root, archive, "local", strings.Repeat("0", 64), ok); e == nil {
		t.Fatal("bad digest accepted")
	}
	if exists(filepath.Join(root, "mods", "ViceLink.dll")) {
		t.Fatal("files installed on invalid hash")
	}
	if _, e := install(root, archive, "local", "", func() error { return errors.New("running") }); e == nil {
		t.Fatal("running game not blocked")
	}
	if _, e := install(root, archive, "local", "", ok); e != nil {
		t.Fatal(e)
	}
	cfg := filepath.Join(root, "mods", "ViceLink", "mp.ini")
	if exists(cfg) {
		t.Fatal("private config from ZIP imported")
	}
	if e := os.WriteFile(cfg, []byte("[mp]\nplayer_name = Test\n"), 0600); e != nil {
		t.Fatal(e)
	}
	p := filepath.Join(root, "mods", "ViceLink.dll")
	old, e := os.ReadFile(p)
	if e != nil {
		t.Fatal(e)
	}
	if e = os.WriteFile(p, []byte("old version fixture"), 0600); e != nil {
		t.Fatal(e)
	}
	b, e := install(root, archive, "v2.4.0", "", ok)
	if e != nil {
		t.Fatal(e)
	}
	got, _ := os.ReadFile(cfg)
	if string(got) != "[mp]\nplayer_name = Test\n" {
		t.Fatal("config overwritten")
	}
	got, _ = os.ReadFile(filepath.Join(b, "mods", "ViceLink.dll"))
	if string(got) != "old version fixture" {
		t.Fatal("backup missing")
	}
	got, _ = os.ReadFile(p)
	if len(got) != len(old) {
		t.Fatal("dll not restored")
	}
	if readState(root).Version != "v2.4.0" {
		t.Fatal("state not saved")
	}
	if exists(filepath.Join(root, ".duo-install.lock")) {
		t.Fatal("lock left behind")
	}
	t.Log("actual ZIP: fresh install, update, backup, configuration preservation, hash rejection, running-game guard passed")
}

func TestRollbackActualPackage(t *testing.T) {
	archive := os.Getenv("DUO_TEST_ARCHIVE")
	if archive == "" {
		t.Skip("Set DUO_TEST_ARCHIVE")
	}
	root := t.TempDir()
	os.WriteFile(filepath.Join(root, "vodka.exe"), []byte("fixture"), 0600)
	ok := func() error { return nil }
	dll := filepath.Join(root, "mods", "ViceLink.dll")
	rvas := filepath.Join(root, "mods", "ViceLink", "rvas.json")
	os.MkdirAll(filepath.Dir(rvas), 0700)
	os.WriteFile(dll, []byte("old dll"), 0600)
	os.WriteFile(rvas, []byte("old rvas"), 0600)
	fail := func(src, dst string) error {
		if strings.Contains(src, ".duo-stage-") && dst == rvas {
			return errors.New("simulated write failure")
		}
		return os.Rename(src, dst)
	}
	if _, err := installWithRename(root, archive, "v2.4.0", "", ok, fail); err == nil {
		t.Fatal("expected failure")
	}
	for path, want := range map[string]string{dll: "old dll", rvas: "old rvas"} {
		b, e := os.ReadFile(path)
		if e != nil || string(b) != want {
			t.Fatalf("rollback did not restore %s: %v", path, e)
		}
	}
	if exists(filepath.Join(root, filepath.FromSlash(stateRel))) {
		t.Fatal("state changed after rollback")
	}
}

type transportFn func(*http.Request) (*http.Response, error)

func (f transportFn) RoundTrip(r *http.Request) (*http.Response, error) { return f(r) }
func TestReleaseDownload(t *testing.T) {
	old := client
	defer func() { client = old }()
	body := "test package"
	h := sha256.Sum256([]byte(body))
	hash := hex.EncodeToString(h[:])
	bad := false
	badDownload := false
	calls := 0
	client = &http.Client{Transport: transportFn(func(r *http.Request) (*http.Response, error) {
		calls++
		var value string
		if r.URL.Hostname() == "api.github.com" {
			digest := "sha256:" + hash
			if bad {
				digest = ""
			}
			value = fmt.Sprintf(`{"tag_name":"v2.4.0","assets":[{"name":"%s","browser_download_url":"https://github.com/%s/releases/download/v2.4.0/%s","size":%d,"digest":"%s"}]}`, assetName, repo, assetName, len(body), digest)
		} else {
			value = body
			if badDownload {
				value = "fake package"
			}
		}
		return &http.Response{StatusCode: 200, Body: io.NopCloser(strings.NewReader(value)), Header: make(http.Header), Request: r}, nil
	})}
	r, a, e := latest(context.Background())
	if e != nil || r.Tag != "v2.4.0" {
		t.Fatalf("release: %v", e)
	}
	path, got, e := download(context.Background(), a)
	if e != nil || got != hash {
		t.Fatalf("download: %v", e)
	}
	defer os.Remove(path)
	if calls != 2 {
		t.Fatal("wrong request count")
	}
	badDownload = true
	if _, _, e = download(context.Background(), a); e == nil {
		t.Fatal("corrupt download accepted")
	}
	bad = true
	if _, _, e = latest(context.Background()); e == nil {
		t.Fatal("unsigned digest metadata accepted")
	}
}

func TestArchiveLayouts(t *testing.T) {
	archive := os.Getenv("DUO_TEST_ARCHIVE")
	if archive == "" {
		t.Skip("Set DUO_TEST_ARCHIVE")
	}
	orig, err := zip.OpenReader(archive)
	if err != nil {
		t.Fatal(err)
	}
	defer orig.Close()
	for _, prefix := range []string{"", "DUO/", "DUO/mods/", "a/b/mods/"} {
		t.Run(prefix, func(t *testing.T) {
			d := t.TempDir()
			p := filepath.Join(d, "package.zip")
			f, err := os.Create(p)
			if err != nil {
				t.Fatal(err)
			}
			w := zip.NewWriter(f)
			for _, z := range orig.File {
				if z.Name != managed[0] && z.Name != managed[1] {
					continue
				}
				r, err := z.Open()
				if err != nil {
					t.Fatal(err)
				}
				dst, err := w.Create(prefix + strings.TrimPrefix(z.Name, "mods/"))
				if err != nil {
					t.Fatal(err)
				}
				if _, err := io.Copy(dst, r); err != nil {
					t.Fatal(err)
				}
				r.Close()
			}
			if err := w.Close(); err != nil {
				t.Fatal(err)
			}
			f.Close()
			files, err := safeExtract(p, filepath.Join(d, "stage"))
			if err != nil || len(files) != 2 {
				t.Fatalf("layout: %v %v", files, err)
			}
		})
	}
}
func TestSourceDiagnostic(t *testing.T) {
	d := t.TempDir()
	p := filepath.Join(d, "source.zip")
	f, err := os.Create(p)
	if err != nil {
		t.Fatal(err)
	}
	w := zip.NewWriter(f)
	dst, err := w.Create("DUO/Cargo.toml")
	if err != nil {
		t.Fatal(err)
	}
	dst.Write([]byte("[workspace]"))
	w.Close()
	f.Close()
	if _, err := safeExtract(p, filepath.Join(d, "stage")); err == nil || !strings.Contains(err.Error(), "архив исходников") {
		t.Fatalf("bad diagnostic: %v", err)
	}
}
func TestAmbiguousArchive(t *testing.T) {
	d := t.TempDir()
	p := filepath.Join(d, "multi.zip")
	f, err := os.Create(p)
	if err != nil {
		t.Fatal(err)
	}
	w := zip.NewWriter(f)
	for _, n := range []string{"a/mods/ViceLink.dll", "a/mods/ViceLink/rvas.json", "b/mods/ViceLink.dll", "b/mods/ViceLink/rvas.json"} {
		dst, err := w.Create(n)
		if err != nil {
			t.Fatal(err)
		}
		dst.Write([]byte("fixture"))
	}
	w.Close()
	f.Close()
	if _, err := safeExtract(p, filepath.Join(d, "stage")); err == nil || !strings.Contains(err.Error(), "несколько комплектов") {
		t.Fatalf("bad diagnostic: %v", err)
	}
}
