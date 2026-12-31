//go:build windows

// Um jogo de mentira, para provar o ajudante e o overlay sem abrir jogo nenhum: janela em DirectX 11 que fecha sozinha.
// Antes da janela tenta sair para a internet e anota o que conseguiu ao lado do executável, em `alvo.txt`.
package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unsafe"
)

var (
	u  = syscall.NewLazyDLL("user32.dll")
	ws = syscall.NewLazyDLL("ws2_32.dll")
	d3 = syscall.NewLazyDLL("d3d11.dll")
)

func p[T any](v *T) uintptr { return uintptr(unsafe.Pointer(v)) }

// Chama a função `i` da tabela de um objeto COM.
func com(o uintptr, i int, a ...uintptr) uintptr {
	t := *(*uintptr)(unsafe.Pointer(o))
	r, _, _ := syscall.SyscallN(*(*uintptr)(unsafe.Pointer(t + uintptr(i)*8)), append([]uintptr{o}, a...)...)
	return r
}

type classe struct {
	tam, estilo       uint32
	proc              uintptr
	a, b              int32
	inst, ic, cur, bg uintptr
	menu, nome        *uint16
	ic2               uintptr
}
type troca struct {
	w, h, num, den, fmt, ord, esc uint32
	amostras, qual, uso, telas    uint32
	jan                           uintptr
	janelada                      int32
	efeito, marcas                uint32
	_                             uint32
}

func rede() string {
	var d [408]byte
	ws.NewProc("WSAStartup").Call(0x202, p(&d[0]))
	erro := func() int { r, _, _ := ws.NewProc("WSAGetLastError").Call(); return int(r) }
	liga := func(ip [4]byte, porta uint16) string {
		s, _, _ := ws.NewProc("socket").Call(2, 1, 6)
		e := [16]byte{2, 0, byte(porta >> 8), byte(porta), ip[0], ip[1], ip[2], ip[3]}
		if r, _, _ := ws.NewProc("connect").Call(s, p(&e[0]), 16); int32(r) != 0 {
			return "erro " + strconv.Itoa(erro())
		}
		return "ligou"
	}
	manda := func() string {
		s, _, _ := ws.NewProc("socket").Call(2, 2, 17)
		e := [16]byte{2, 0, 0, 53, 8, 8, 8, 8}
		b := [4]byte{}
		if r, _, _ := ws.NewProc("sendto").Call(s, p(&b[0]), 4, 0, p(&e[0]), 16); int32(r) < 0 {
			return "erro " + strconv.Itoa(erro())
		}
		return "enviou"
	}
	var r uintptr
	n, porta := append([]byte("archlinux.org"), 0), append([]byte("443"), 0)
	nome, _, _ := ws.NewProc("getaddrinfo").Call(p(&n[0]), p(&porta[0]), 0, p(&r))
	return fmt.Sprintf("tcp internet: %s\nudp internet: %s\nnome: %d\nsteam neste pc: %s\n", liga([4]byte{1, 1, 1, 1}, 443), manda(), int32(nome), liga([4]byte{127, 0, 0, 1}, 57343))
}

func main() {
	runtime.LockOSThread()
	eu, _ := os.Executable()
	saida := filepath.Join(filepath.Dir(eu), "alvo.txt")
	t := rede() + "appid: " + os.Getenv("SteamAppId") + "\n"
	os.WriteFile(saida, []byte(t), 0o644)
	// Faz de conta que o anti-cheat apareceu no meio.
	if f := filepath.Join(filepath.Dir(eu), "start_protected_game.exe"); os.Getenv("ALVO_ANTICHEAT") != "" && !strings.EqualFold(eu, f) {
		time.AfterFunc(6*time.Second, func() { exec.Command(f).Start() })
	}
	dura := 20
	if n, e := strconv.Atoi(strings.TrimSpace(os.Getenv("ALVO_SEGUNDOS"))); e == nil {
		dura = n
	}
	nome, _ := syscall.UTF16PtrFromString("Alvo")
	padrao := u.NewProc("DefWindowProcW")
	c := classe{proc: syscall.NewCallback(func(h, m, w, l uintptr) uintptr { r, _, _ := padrao.Call(h, m, w, l); return r }), nome: nome}
	c.tam = uint32(unsafe.Sizeof(c))
	u.NewProc("RegisterClassExW").Call(p(&c))
	const w, h = 1600, 900
	j, _, _ := u.NewProc("CreateWindowExW").Call(0, p(nome), p(nome), 0x90000000, 0, 0, w, h, 0, 0, 0, 0)
	s := troca{w: w, h: h, num: 60, den: 1, fmt: 28, amostras: 1, uso: 0x20, telas: 2, jan: j, janelada: 1}
	var sc, dev, ctx uintptr
	r, _, _ := d3.NewProc("D3D11CreateDeviceAndSwapChain").Call(0, 1, 0, 0, 0, 0, 7, p(&s), p(&sc), p(&dev), 0, p(&ctx))
	if int32(r) < 0 {
		os.WriteFile(saida, []byte(t+fmt.Sprintf("d3d11: erro %x\n", uint32(r))), 0o644)
		return
	}
	textura := syscall.GUID{Data1: 0x6f15aaf2, Data2: 0xd208, Data3: 0x4e89, Data4: [8]byte{0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c}}
	quadros, cor := 0, [4]float32{0.08, 0.12, 0.2, 1}
	var m [48]byte
	for fim := time.Now().Add(time.Duration(dura) * time.Second); time.Now().Before(fim); quadros++ {
		for {
			if r, _, _ := u.NewProc("PeekMessageW").Call(p(&m[0]), 0, 0, 0, 1); r == 0 {
				break
			}
			u.NewProc("DispatchMessageW").Call(p(&m[0]))
		}
		var tela, alvo uintptr
		com(sc, 9, 0, p(&textura), p(&tela))
		com(dev, 9, tela, 0, p(&alvo))
		com(ctx, 50, alvo, p(&cor[0]))
		com(alvo, 2)
		com(tela, 2)
		com(sc, 8, 1, 0)
	}
	os.WriteFile(saida, []byte(t+fmt.Sprintf("d3d11: ok, %d quadros\n", quadros)), 0o644)
}
