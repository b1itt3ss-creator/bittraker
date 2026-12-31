//go:build windows

// O lado Windows de abrir um jogo no Linux. Roda dentro do Proton, no mesmo prefixo do jogo, e faz o que `nucleo/src/abrir/windows.rs` faz no Windows:
// abre o jogo e, só no processo que ele mesmo criou, põe o overlay. Nada é gravado na pasta do jogo.
// Uso: ajudante.exe <pedido.json>. O que acontece sai, uma palavra por linha, no arquivo que o pedido diz; os textos são do Bittraker.
package main

import (
	"encoding/json"
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"
	"time"
	"unsafe"
)

type pedido struct {
	Exe, Overlay, Dados, API, Appid, Estado string
	Offline                                 bool
	Bloqueia                                []string
}

const (
	suspenso    = 0x4
	acessoTotal = 0x1fffff
	reserva     = 0x3000
	leEscreve   = 0x4
	solta       = 0x8000
)

var (
	kernel         = syscall.NewLazyDLL("kernel32.dll")
	janelas        = syscall.NewLazyDLL("user32.dll")
	loadLibrary    = kernel.NewProc("LoadLibraryW")
	alocaEm        = kernel.NewProc("VirtualAllocEx")
	soltaEm        = kernel.NewProc("VirtualFreeEx")
	escreveEm      = kernel.NewProc("WriteProcessMemory")
	threadEm       = kernel.NewProc("CreateRemoteThread")
	fimDaThread    = kernel.NewProc("GetExitCodeThread")
	resume         = syscall.NewLazyDLL("ntdll.dll").NewProc("NtResumeProcess")
	cadaJanela     = janelas.NewProc("EnumWindows")
	donoDaJanela   = janelas.NewProc("GetWindowThreadProcessId")
	janelaVisivel  = janelas.NewProc("IsWindowVisible")
	achou, procura uint32
	olha           = syscall.NewCallback(func(h, _ uintptr) uintptr {
		var pid uint32
		donoDaJanela.Call(h, uintptr(unsafe.Pointer(&pid)))
		if v, _, _ := janelaVisivel.Call(h); pid == procura && v != 0 {
			achou = pid
			return 0
		}
		return 1
	})
)

func temJanela(pid uint32) bool {
	achou, procura = 0, pid
	cadaJanela.Call(olha, 0)
	return achou != 0
}

// Os programas abertos neste prefixo. Os do Linux e os dos outros jogos quem olha é o Bittraker.
func programas() (v []string) {
	s, e := syscall.CreateToolhelp32Snapshot(syscall.TH32CS_SNAPPROCESS, 0)
	if e != nil {
		return
	}
	defer syscall.CloseHandle(s)
	p := syscall.ProcessEntry32{}
	p.Size = uint32(unsafe.Sizeof(p))
	for e = syscall.Process32First(s, &p); e == nil; e = syscall.Process32Next(s, &p) {
		v = append(v, strings.ToLower(syscall.UTF16ToString(p.ExeFile[:])))
	}
	return
}

func injeta(p syscall.Handle, dll string) error {
	c, e := syscall.UTF16FromString(dll)
	if e != nil {
		return e
	}
	n := uintptr(len(c) * 2)
	m, _, _ := alocaEm.Call(uintptr(p), 0, n, reserva, leEscreve)
	if m == 0 {
		return errors.New("acesso")
	}
	if ok, _, _ := escreveEm.Call(uintptr(p), m, uintptr(unsafe.Pointer(&c[0])), n, 0); ok == 0 {
		soltaEm.Call(uintptr(p), m, 0, solta)
		return errors.New("escrita")
	}
	t, _, _ := threadEm.Call(uintptr(p), 0, 0, loadLibrary.Addr(), m, 0, 0)
	if t == 0 {
		soltaEm.Call(uintptr(p), m, 0, solta)
		return errors.New("inicio")
	}
	defer syscall.CloseHandle(syscall.Handle(t))
	// Só solta a memória se a thread terminou de ler o caminho.
	if r, _ := syscall.WaitForSingleObject(syscall.Handle(t), 15000); r != 0 {
		return errors.New("resposta")
	}
	var fim uint32
	fimDaThread.Call(t, uintptr(unsafe.Pointer(&fim)))
	soltaEm.Call(uintptr(p), m, 0, solta)
	if fim == 0 {
		return errors.New("recusa")
	}
	return nil
}

// Com o jogo ainda parado, põe a DLL que fecha a rede dele. Só se ela confirmar o jogo começa a rodar.
func fechaRede(p syscall.Handle, dll, aviso string) error {
	if e := injeta(p, dll); e != nil {
		return e
	}
	for t := time.Now(); !existe(aviso); time.Sleep(50 * time.Millisecond) {
		if time.Since(t) > 10*time.Second {
			return errors.New("rede")
		}
	}
	if r, _, _ := resume.Call(uintptr(p)); int32(r) < 0 {
		return errors.New("parado")
	}
	return nil
}

func existe(f string) bool { _, e := os.Stat(f); return e == nil }
func com(f, fim string) string {
	return strings.TrimSuffix(f, filepath.Ext(f)) + fim
}

func main() {
	if len(os.Args) != 2 {
		os.Exit(2)
	}
	var p pedido
	if b, e := os.ReadFile(os.Args[1]); e != nil || json.Unmarshal(b, &p) != nil {
		os.Exit(2)
	}
	diz := func(s string) {
		if f, e := os.OpenFile(p.Estado, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o644); e == nil {
			f.WriteString(s + "\n")
			f.Close()
		}
	}
	if e := joga(p, diz); e != nil {
		diz("erro:" + e.Error())
		os.Exit(1)
	}
	diz("parado")
}

func joga(p pedido, diz func(string)) error {
	proibido := func(l []string) bool {
		for _, n := range l {
			for _, b := range p.Bloqueia {
				if strings.EqualFold(b, n) {
					return true
				}
			}
		}
		return false
	}
	anticheat := func(l []string) bool {
		for _, n := range l {
			if strings.HasPrefix(n, "easyanticheat") {
				return true
			}
		}
		return false
	}
	antes := programas()
	if p.Offline && p.Overlay == "" {
		return errors.New("falta")
	}
	if p.Offline && anticheat(antes) {
		return errors.New("anticheat-antes")
	}
	for _, n := range antes {
		if strings.EqualFold(n, filepath.Base(p.Exe)) || proibido(antes) {
			return errors.New("aberto-fora")
		}
	}
	pronto, rede := com(p.Dados, ".ok"), com(p.Dados, ".rede")
	os.Remove(pronto)
	os.Remove(rede)
	if existe(rede) {
		return errors.New("rede")
	}

	// Com o appid no ambiente a Steam não reabre o jogo pelo executável que liga o anti-cheat.
	c := exec.Command(p.Exe)
	c.Dir = filepath.Dir(p.Exe)
	c.Env = append(os.Environ(), "SteamAppId="+p.Appid, "SteamGameId="+p.Appid)
	if p.Overlay != "" {
		c.Env = append(c.Env, "TRACKER_OVERLAY="+p.Dados, "TRACKER_API="+p.API)
	}
	c.SysProcAttr = &syscall.SysProcAttr{}
	if p.Offline {
		c.SysProcAttr.CreationFlags = suspenso
	}
	if e := c.Start(); e != nil {
		return errors.New("abrir")
	}
	pid := uint32(c.Process.Pid)
	h, e := syscall.OpenProcess(acessoTotal, false, pid)
	if e != nil {
		c.Process.Kill()
		return errors.New("acesso")
	}
	defer syscall.CloseHandle(h)
	if p.Offline {
		if e := fechaRede(h, p.Overlay, rede); e != nil {
			c.Process.Kill()
			c.Wait()
			return errors.New("offline-" + e.Error())
		}
	}
	var janela time.Time
	dentro, visto := p.Offline || p.Overlay == "", false
	for {
		if r, _ := syscall.WaitForSingleObject(h, 500); r == 0 {
			return nil
		}
		agora := programas()
		if proibido(agora) {
			c.Process.Kill()
			c.Wait()
			return errors.New("anticheat")
		}
		if janela.IsZero() {
			if !temJanela(pid) {
				continue
			}
			janela = time.Now()
			diz("aberto")
		}
		if !dentro && time.Since(janela) > 4*time.Second {
			dentro = true
			if anticheat(agora) {
				diz("sem:anticheat")
			} else if e := injeta(h, p.Overlay); e != nil {
				diz("sem:" + e.Error())
			}
		}
		if !visto && existe(pronto) {
			visto = true
			diz("pronto")
		}
	}
}
